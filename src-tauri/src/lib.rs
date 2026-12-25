use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "pdf", "doc", "docx", "js", "mjs", "cjs", "ts", "mts", "cts", "tsx",
    "jsx", "rs", "py", "go", "java", "c", "h", "cc", "cpp", "hpp", "html", "htm", "css", "scss",
    "json", "yaml", "yml", "toml", "sh", "bash", "sql", "xml", "vue", "svelte",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileEntry {
    path: String,
    name: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mark {
    id: String,
    #[serde(rename = "type")]
    mark_type: String,
    format: String,
    color: String,
    note: String,
    #[serde(rename = "createdAt")]
    created_at: u64,
    #[serde(rename = "updatedAt")]
    updated_at: u64,
    anchor: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    orphan: Option<bool>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sidecar {
    version: u32,
    file: String,
    file_size: u64,
    mtime: u64,
    marks: Vec<Mark>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    file_size: u64,
    mtime: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShareManifest {
    version: u32,
    file: String,
    file_size: u64,
    mtime: u64,
    sha256: String,
    has_sidecar: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportedSharePackage {
    directory: String,
    file_path: String,
}

const SHARE_MANIFEST_NAME: &str = "manifest.json";
const SHARE_DOCUMENT_DIRECTORY: &str = "document";
const SHARE_MANIFEST_MAX_SIZE: u64 = 1024 * 1024;
const SHARE_SIDECAR_MAX_SIZE: u64 = 64 * 1024 * 1024;

fn file_info(path: &Path) -> Result<FileInfo, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    let mtime = metadata
        .modified()
        .map_err(|error| error.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis() as u64;
    Ok(FileInfo {
        file_size: metadata.len(),
        mtime,
    })
}

impl Sidecar {
    fn for_source(source_path: &Path, marks: Vec<Mark>) -> Result<Self, String> {
        let info = file_info(source_path)?;
        let file = source_path
            .file_name()
            .ok_or_else(|| "Source path has no filename".to_string())?
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            version: 1,
            file,
            file_size: info.file_size,
            mtime: info.mtime,
            marks,
        })
    }
}

fn sidecar_path(source_path: &Path) -> Result<PathBuf, String> {
    let file_name = source_path
        .file_name()
        .ok_or_else(|| "Source path has no filename".to_string())?;
    let mut sidecar_name = file_name.to_os_string();
    sidecar_name.push(".marks.json");
    Ok(source_path.with_file_name(sidecar_name))
}

fn read_sidecar_for(source_path: &Path) -> Result<Option<Sidecar>, String> {
    let path = sidecar_path(source_path)?;
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| format!("Invalid sidecar JSON: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn write_sidecar_for(source_path: &Path, marks: Vec<Mark>) -> Result<Sidecar, String> {
    let sidecar = Sidecar::for_source(source_path, marks)?;
    let target = sidecar_path(source_path)?;
    let parent = target
        .parent()
        .ok_or_else(|| "Sidecar has no parent directory".to_string())?;
    let file_name = target
        .file_name()
        .ok_or_else(|| "Sidecar has no filename".to_string())?
        .to_string_lossy();
    let temp = parent.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer_pretty(&mut file, &sidecar).map_err(|error| error.to_string())?;
        file.write_all(b"\n").map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        replace_file(&temp, &target).map_err(|error| error.to_string())?;
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(sidecar)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(not(windows))]
fn replace_file(temp: &Path, target: &Path) -> std::io::Result<()> {
    fs::rename(temp, target)
}

#[cfg(windows)]
fn replace_file(temp: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let temp: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            temp.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[tauri::command]
fn read_sidecar(source_path: String) -> Result<Option<Sidecar>, String> {
    read_sidecar_for(Path::new(&source_path))
}

#[tauri::command]
fn write_sidecar(source_path: String, sidecar: Sidecar) -> Result<Sidecar, String> {
    if sidecar.version != 1 {
        return Err("Unsupported sidecar version".into());
    }
    write_sidecar_for(Path::new(&source_path), sidecar.marks)
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| error.to_string())
}

#[tauri::command]
fn read_file_bytes(path: String) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| error.to_string())
}

struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn create() -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!(
            "lightmark-docx-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).map_err(|error| format!("创建 DOC 转换临时目录失败：{error}"))?;
        Ok(Self(path))
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn soffice_program() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        for variable in ["PROGRAMFILES", "PROGRAMFILES(X86)"] {
            if let Some(root) = std::env::var_os(variable) {
                let candidate = PathBuf::from(root)
                    .join("LibreOffice")
                    .join("program")
                    .join("soffice.exe");
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let candidate = PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice");
        if candidate.is_file() {
            return candidate;
        }
    }

    PathBuf::from("soffice")
}

fn missing_soffice_message() -> &'static str {
    "未检测到 LibreOffice（soffice）。请安装 LibreOffice，或将文件另存为 .docx 后再打开。"
}

fn converted_docx_path(directory: &Path, input: &Path) -> Result<PathBuf, String> {
    let stem = input
        .file_stem()
        .ok_or_else(|| "DOC 文件名无效".to_string())?;
    let mut name = stem.to_os_string();
    name.push(".docx");
    Ok(directory.join(name))
}

fn convert_doc_to_docx(path: &Path) -> Result<Vec<u8>, String> {
    let input = path
        .canonicalize()
        .map_err(|error| format!("无法读取 DOC 文件：{error}"))?;
    let temp = TemporaryDirectory::create()?;
    let program = soffice_program();
    let mut child = Command::new(&program)
        .args(["--headless", "--convert-to", "docx", "--outdir"])
        .arg(&temp.0)
        .arg(&input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                missing_soffice_message().to_string()
            } else {
                format!("启动 LibreOffice 失败：{error}")
            }
        })?;

    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match child
            .try_wait()
            .map_err(|error| format!("等待 LibreOffice 转换失败：{error}"))?
        {
            Some(status) if status.success() => break,
            Some(status) => {
                return Err(format!(
                    "LibreOffice 转换失败（退出码：{}）。请将文件另存为 .docx 后重试。",
                    status
                        .code()
                        .map_or_else(|| "未知".to_string(), |code| code.to_string())
                ));
            }
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("LibreOffice 转换超时（60 秒）。请将文件另存为 .docx 后重试。".into());
            }
            None => thread::sleep(Duration::from_millis(100)),
        }
    }

    let output = converted_docx_path(&temp.0, &input)?;
    let bytes = fs::read(&output).map_err(|error| {
        format!("LibreOffice 未生成 DOCX 文件：{error}。请将文件另存为 .docx 后重试。")
    })?;
    if bytes.is_empty() {
        return Err("LibreOffice 生成了空 DOCX 文件。请将文件另存为 .docx 后重试。".into());
    }
    Ok(bytes)
}

#[tauri::command]
fn convert_doc_to_docx_optional(path: String) -> Result<Vec<u8>, String> {
    convert_doc_to_docx(Path::new(&path))
}

#[tauri::command]
fn get_file_info(path: String) -> Result<FileInfo, String> {
    file_info(Path::new(&path))
}

#[tauri::command]
fn read_file_range(path: String, offset: u64, length: usize) -> Result<Vec<u8>, String> {
    read_file_range_from(Path::new(&path), offset, length)
}

fn read_file_range_from(path: &Path, offset: u64, length: usize) -> Result<Vec<u8>, String> {
    const MAX_RANGE_LENGTH: usize = 1024 * 1024;
    if length > MAX_RANGE_LENGTH {
        return Err("File range request exceeds 1 MiB".into());
    }
    let info = file_info(path)?;
    if offset >= info.file_size || length == 0 {
        return Ok(Vec::new());
    }
    let length = length.min((info.file_size - offset) as usize);
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

#[tauri::command]
fn export_share_package(path: String, destination: String) -> Result<(), String> {
    export_share_package_to(Path::new(&path), Path::new(&destination))
}

fn export_share_package_to(source_path: &Path, archive_path: &Path) -> Result<(), String> {
    if archive_path.exists() && source_path.canonicalize().ok() == archive_path.canonicalize().ok()
    {
        return Err("分享包不能覆盖原文件。".into());
    }
    let source_name = source_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "原文件名无效，无法导出分享包。".to_string())?;
    validate_share_filename(source_name)?;
    let source_info =
        file_info(source_path).map_err(|error| format!("读取原文件信息失败：{error}"))?;
    let source_hash =
        hash_file(source_path).map_err(|error| format!("计算原文件校验值失败：{error}"))?;
    let sidecar_path = sidecar_path(source_path)?;
    let has_sidecar = sidecar_path.is_file();
    if has_sidecar
        && fs::metadata(&sidecar_path)
            .map_err(|error| format!("读取标注文件信息失败：{error}"))?
            .len()
            > SHARE_SIDECAR_MAX_SIZE
    {
        return Err("标注文件超过分享包允许大小。".into());
    }
    let manifest = ShareManifest {
        version: 1,
        file: source_name.to_string(),
        file_size: source_info.file_size,
        mtime: source_info.mtime,
        sha256: source_hash.clone(),
        has_sidecar,
    };

    let output = File::create(archive_path).map_err(|error| format!("创建分享包失败：{error}"))?;
    let mut archive = ZipWriter::new(output);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    archive
        .start_file(SHARE_MANIFEST_NAME, options)
        .map_err(|error| format!("写入分享包清单失败：{error}"))?;
    serde_json::to_writer_pretty(&mut archive, &manifest)
        .map_err(|error| format!("序列化分享包清单失败：{error}"))?;

    let document_entry = format!("{SHARE_DOCUMENT_DIRECTORY}/{source_name}");
    archive
        .start_file(document_entry, options)
        .map_err(|error| format!("写入分享包文档失败：{error}"))?;
    let mut source = File::open(source_path).map_err(|error| format!("打开原文件失败：{error}"))?;
    let copied_hash = copy_and_hash(&mut source, &mut archive)
        .map_err(|error| format!("打包原文件失败：{error}"))?;
    if copied_hash != source_hash {
        return Err("打包过程中原文件发生变化，请重试。".into());
    }

    if has_sidecar {
        let sidecar_name = format!("{source_name}.marks.json");
        archive
            .start_file(
                format!("{SHARE_DOCUMENT_DIRECTORY}/{sidecar_name}"),
                options,
            )
            .map_err(|error| format!("写入标注文件失败：{error}"))?;
        let mut sidecar =
            File::open(sidecar_path).map_err(|error| format!("打开标注文件失败：{error}"))?;
        io::copy(&mut sidecar, &mut archive)
            .map_err(|error| format!("打包标注文件失败：{error}"))?;
    }

    archive
        .finish()
        .map_err(|error| format!("完成分享包失败：{error}"))?;
    Ok(())
}

#[tauri::command]
fn import_share_package(path: String) -> Result<ImportedSharePackage, String> {
    import_share_package_from(Path::new(&path))
}

fn import_share_package_from(archive_path: &Path) -> Result<ImportedSharePackage, String> {
    let input = File::open(archive_path).map_err(|error| format!("打开分享包失败：{error}"))?;
    let mut archive = ZipArchive::new(input).map_err(|error| format!("分享包格式无效：{error}"))?;
    if archive.len() < 2 || archive.len() > 3 {
        return Err("分享包内容数量不正确。".into());
    }

    let mut entry_names = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("读取分享包目录失败：{error}"))?;
        if entry.is_dir() {
            return Err("分享包不能包含目录项。".into());
        }
        entry_names.push(entry.name().to_string());
    }
    if !entry_names.iter().any(|name| name == SHARE_MANIFEST_NAME) {
        return Err("分享包缺少 manifest.json。".into());
    }
    let manifest_size = archive
        .by_name(SHARE_MANIFEST_NAME)
        .map_err(|error| format!("读取分享包清单失败：{error}"))?
        .size();
    if manifest_size > SHARE_MANIFEST_MAX_SIZE {
        return Err("分享包清单超过允许大小。".into());
    }
    let manifest: ShareManifest = serde_json::from_reader(
        archive
            .by_name(SHARE_MANIFEST_NAME)
            .map_err(|error| format!("读取分享包清单失败：{error}"))?,
    )
    .map_err(|error| format!("分享包清单无效：{error}"))?;
    if manifest.version != 1 {
        return Err("不支持此分享包版本。".into());
    }
    validate_share_filename(&manifest.file)?;
    if manifest.sha256.len() != 64 || !manifest.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("分享包文件校验值无效。".into());
    }

    let document_entry = format!("{SHARE_DOCUMENT_DIRECTORY}/{}", manifest.file);
    let sidecar_filename = format!("{}.marks.json", manifest.file);
    let sidecar_entry = format!("{SHARE_DOCUMENT_DIRECTORY}/{sidecar_filename}");
    let expected_count = if manifest.has_sidecar { 3 } else { 2 };
    let expected_entries = if manifest.has_sidecar {
        vec![
            SHARE_MANIFEST_NAME.to_string(),
            document_entry.clone(),
            sidecar_entry.clone(),
        ]
    } else {
        vec![SHARE_MANIFEST_NAME.to_string(), document_entry.clone()]
    };
    if archive.len() != expected_count
        || entry_names
            .iter()
            .any(|name| !expected_entries.contains(name))
    {
        return Err("分享包包含缺失或未声明的文件。".into());
    }
    let document_size = archive
        .by_name(&document_entry)
        .map_err(|error| format!("分享包缺少原文件：{error}"))?
        .size();
    if document_size != manifest.file_size {
        return Err("分享包中的原文件大小与清单不符。".into());
    }
    if manifest.has_sidecar {
        let sidecar_size = archive
            .by_name(&sidecar_entry)
            .map_err(|error| format!("分享包缺少标注文件：{error}"))?
            .size();
        if sidecar_size > SHARE_SIDECAR_MAX_SIZE {
            return Err("分享包标注文件超过允许大小。".into());
        }
    }

    let parent = archive_path.parent().unwrap_or_else(|| Path::new("."));
    let base_name = archive_path
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("LightMark 分享包");
    let destination = create_unique_import_directory(parent, base_name)?;
    let result = (|| {
        let document_path = destination.join(&manifest.file);
        let mut document_entry = archive
            .by_name(&document_entry)
            .map_err(|error| format!("读取分享包原文件失败：{error}"))?;
        let mut imported_document = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&document_path)
            .map_err(|error| format!("创建导入文件失败：{error}"))?;
        let imported_hash = copy_and_hash(&mut document_entry, &mut imported_document)
            .map_err(|error| format!("解压原文件失败：{error}"))?;
        imported_document
            .sync_all()
            .map_err(|error| format!("写入导入文件失败：{error}"))?;
        drop(imported_document);
        if imported_hash != manifest.sha256 {
            return Err("原文件校验失败，分享包可能已损坏或被修改。".into());
        }
        drop(document_entry);

        if manifest.has_sidecar {
            let sidecar_path = destination.join(&sidecar_filename);
            let mut sidecar_entry = archive
                .by_name(&sidecar_entry)
                .map_err(|error| format!("读取分享包标注失败：{error}"))?;
            let mut sidecar_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&sidecar_path)
                .map_err(|error| format!("创建导入标注文件失败：{error}"))?;
            io::copy(&mut sidecar_entry, &mut sidecar_file)
                .map_err(|error| format!("解压标注文件失败：{error}"))?;
            sidecar_file
                .sync_all()
                .map_err(|error| format!("写入导入标注文件失败：{error}"))?;
            drop(sidecar_file);

            let imported_sidecar: Sidecar = serde_json::from_reader(
                File::open(&sidecar_path)
                    .map_err(|error| format!("读取导入标注文件失败：{error}"))?,
            )
            .map_err(|error| format!("导入标注文件格式无效：{error}"))?;
            if imported_sidecar.version != 1 || imported_sidecar.file != manifest.file {
                return Err("分享包中的标注与原文件不匹配。".into());
            }
            if imported_sidecar.file_size == manifest.file_size
                && imported_sidecar.mtime == manifest.mtime
            {
                write_sidecar_for(&document_path, imported_sidecar.marks)
                    .map_err(|error| format!("恢复标注文件信息失败：{error}"))?;
            }
        }

        Ok(ImportedSharePackage {
            directory: destination.to_string_lossy().into_owned(),
            file_path: document_path.to_string_lossy().into_owned(),
        })
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&destination);
    }
    result
}

fn validate_share_filename(file_name: &str) -> Result<(), String> {
    if file_name.is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains(['/', '\\', ':', '\0'])
        || Path::new(file_name)
            .file_name()
            .and_then(|name| name.to_str())
            != Some(file_name)
    {
        return Err("分享包中的文件名不安全。".into());
    }
    Ok(())
}

fn create_unique_import_directory(parent: &Path, base_name: &str) -> Result<PathBuf, String> {
    let sanitized_name: String = base_name
        .chars()
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let base_name = sanitized_name.trim_end_matches([' ', '.']);
    let base_name = if base_name.is_empty() {
        "LightMark 分享包".to_string()
    } else {
        base_name.to_string()
    };
    for suffix in 0..10_000u32 {
        let name = if suffix == 0 {
            base_name.clone()
        } else {
            format!("{base_name} ({suffix})")
        };
        let candidate = parent.join(name);
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("创建导入文件夹失败：{error}")),
        }
    }
    Err("无法为导入文件创建独立文件夹。".into())
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex_digest(hasher.finalize().as_slice()))
}

fn copy_and_hash(reader: &mut impl Read, writer: &mut impl Write) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        writer.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
    }
    Ok(hex_digest(hasher.finalize().as_slice()))
}

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[tauri::command]
fn list_supported_files(path: String) -> Result<Vec<FileEntry>, String> {
    let directory = Path::new(&path);
    let entries = fs::read_dir(directory).map_err(|error| error.to_string())?;
    let mut files = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let supported = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| {
                SUPPORTED_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            })
            .unwrap_or(false);
        if supported {
            let name = entry.file_name().to_string_lossy().into_owned();
            files.push(FileEntry {
                path: path.to_string_lossy().into_owned(),
                name,
            });
        }
    }
    files.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    Ok(files)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            read_text_file,
            read_file_bytes,
            convert_doc_to_docx_optional,
            get_file_info,
            read_file_range,
            export_share_package,
            import_share_package,
            list_supported_files,
            read_sidecar,
            write_sidecar
        ])
        .run(tauri::generate_context!())
        .expect("error while running LightMark");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_extensions_include_stage_one_formats_only() {
        assert!(SUPPORTED_EXTENSIONS.contains(&"txt"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"md"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"rs"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"pdf"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"docx"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"doc"));
    }

    #[test]
    fn sidecar_path_appends_to_the_full_original_filename() {
        assert_eq!(
            sidecar_path(Path::new("folder/report.md")).unwrap(),
            PathBuf::from("folder/report.md.marks.json")
        );
    }

    #[test]
    fn sidecar_write_replaces_existing_json_atomically() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("a.txt");
        fs::write(&source, "read only").unwrap();
        let first = write_sidecar_for(&source, Vec::new()).unwrap();
        assert_eq!(first.file, "a.txt");
        let second = write_sidecar_for(&source, Vec::new()).unwrap();
        assert_eq!(second.file_size, 9);
        let read_back = read_sidecar_for(&source).unwrap().unwrap();
        assert_eq!(read_back.version, 1);
        assert!(read_back.marks.is_empty());
        assert_eq!(fs::read_to_string(source).unwrap(), "read only");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn sidecar_roundtrips_pdf_anchor_shape_without_modifying_the_pdf() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-pdf-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("sample.pdf");
        let source_bytes = b"fake read-only pdf bytes";
        fs::write(&source, source_bytes).unwrap();
        let anchor = serde_json::json!({
            "page": 2,
            "rects": [{"x": 10.0, "y": 20.0, "width": 30.0, "height": 8.0}],
            "textQuote": "selected text",
            "prefix": "before ",
            "suffix": " after"
        });
        let mark = Mark {
            id: "pdf-mark".into(),
            mark_type: "highlight".into(),
            format: "pdf".into(),
            color: "#ffe58f".into(),
            note: String::new(),
            created_at: 1,
            updated_at: 1,
            anchor: anchor.clone(),
            orphan: None,
        };
        write_sidecar_for(&source, vec![mark]).unwrap();
        let read_back = read_sidecar_for(&source).unwrap().unwrap();
        assert_eq!(read_back.marks[0].anchor, anchor);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn pdf_range_reads_only_requested_bytes_and_clamps_at_eof() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-range-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("large.pdf");
        fs::write(&source, b"0123456789").unwrap();
        assert_eq!(read_file_range_from(&source, 3, 4).unwrap(), b"3456");
        assert_eq!(read_file_range_from(&source, 8, 8).unwrap(), b"89");
        assert!(read_file_range_from(&source, 0, 1024 * 1024 + 1).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"0123456789");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn temporary_conversion_directory_is_removed_when_scope_ends() {
        let path;
        {
            let directory = TemporaryDirectory::create().unwrap();
            path = directory.0.clone();
            assert!(path.is_dir());
        }
        assert!(!path.exists());
    }

    #[test]
    fn converted_docx_path_preserves_dots_in_the_original_filename() {
        assert_eq!(
            converted_docx_path(Path::new("C:/temp"), Path::new("annual.report.doc")).unwrap(),
            PathBuf::from("C:/temp/annual.report.docx")
        );
    }

    #[test]
    fn missing_soffice_error_instructs_user_to_save_as_docx() {
        let message = missing_soffice_message();
        assert!(message.contains("LibreOffice"));
        assert!(message.contains("另存为 .docx"));
    }

    #[test]
    fn doc_conversion_without_soffice_returns_save_as_guidance() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-doc-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("legacy.doc");
        fs::write(&source, b"not a real Word document").unwrap();

        if Command::new(soffice_program())
            .arg("--version")
            .output()
            .is_err()
        {
            let error = convert_doc_to_docx(&source).unwrap_err();
            assert!(error.contains("未检测到 LibreOffice"));
            assert!(error.contains("另存为 .docx"));
        }

        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn share_package_roundtrip_preserves_original_and_valid_pdf_marks() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-share-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("report.pdf");
        let archive = directory.join("report-share.zip");
        let original = b"sample PDF bytes preserved by share export";
        fs::write(&source, original).unwrap();
        let mark = Mark {
            id: "shared-mark".into(),
            mark_type: "highlight".into(),
            format: "pdf".into(),
            color: "#ffe58f".into(),
            note: String::new(),
            created_at: 1,
            updated_at: 1,
            anchor: serde_json::json!({
                "page": 1,
                "rects": [{"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0}],
                "textQuote": "selected text",
                "prefix": "before ",
                "suffix": " after"
            }),
            orphan: None,
        };
        write_sidecar_for(&source, vec![mark]).unwrap();

        export_share_package_to(&source, &archive).unwrap();
        let imported = import_share_package_from(&archive).unwrap();
        let imported_source = Path::new(&imported.file_path);
        let imported_sidecar = read_sidecar_for(imported_source).unwrap().unwrap();
        let imported_info = file_info(imported_source).unwrap();

        assert_eq!(fs::read(imported_source).unwrap(), original);
        assert_eq!(imported_sidecar.marks[0].id, "shared-mark");
        assert_eq!(imported_sidecar.file_size, imported_info.file_size);
        assert_eq!(imported_sidecar.mtime, imported_info.mtime);
        assert_eq!(
            Path::new(&imported.directory)
                .join("report.pdf.marks.json")
                .is_file(),
            true
        );
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn share_package_rejects_unsafe_source_names() {
        assert!(validate_share_filename("report.pdf").is_ok());
        assert!(validate_share_filename("../report.pdf").is_err());
        assert!(validate_share_filename("folder\\report.pdf").is_err());
        assert!(validate_share_filename("C:report.pdf").is_err());
        assert!(validate_share_filename("").is_err());
    }

    #[test]
    fn share_package_import_keeps_files_without_a_sidecar_unmarked() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-share-empty-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("notes.txt");
        let archive = directory.join("notes-share.zip");
        fs::write(&source, "plain document").unwrap();

        export_share_package_to(&source, &archive).unwrap();
        let imported = import_share_package_from(&archive).unwrap();

        assert_eq!(
            fs::read_to_string(&imported.file_path).unwrap(),
            "plain document"
        );
        assert!(
            read_sidecar_for(Path::new(&imported.file_path))
                .unwrap()
                .is_none()
        );
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn share_package_import_rejects_changed_document_bytes() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-share-integrity-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("report.pdf");
        let archive = directory.join("report-share.zip");
        let changed_archive = directory.join("changed-share.zip");
        fs::write(&source, b"original bytes").unwrap();
        assert!(export_share_package_to(&source, &source).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"original bytes");
        export_share_package_to(&source, &archive).unwrap();

        let mut original_archive = ZipArchive::new(File::open(&archive).unwrap()).unwrap();
        let mut manifest = Vec::new();
        original_archive
            .by_name(SHARE_MANIFEST_NAME)
            .unwrap()
            .read_to_end(&mut manifest)
            .unwrap();
        let mut document = Vec::new();
        original_archive
            .by_name("document/report.pdf")
            .unwrap()
            .read_to_end(&mut document)
            .unwrap();
        drop(original_archive);
        document[0] = b'X';

        let mut changed = ZipWriter::new(File::create(&changed_archive).unwrap());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        changed.start_file(SHARE_MANIFEST_NAME, options).unwrap();
        changed.write_all(&manifest).unwrap();
        changed.start_file("document/report.pdf", options).unwrap();
        changed.write_all(&document).unwrap();
        changed.finish().unwrap();

        assert!(import_share_package_from(&changed_archive).is_err());
        assert!(!directory.join("changed-share").exists());
        let _ = fs::remove_dir_all(directory);
    }
}
