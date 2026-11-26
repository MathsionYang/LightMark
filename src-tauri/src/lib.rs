use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::UNIX_EPOCH,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "pdf", "js", "mjs", "cjs", "ts", "mts", "cts", "tsx", "jsx", "rs",
    "py", "go", "java", "c", "h", "cc", "cpp", "hpp", "html", "htm", "css", "scss", "json", "yaml",
    "yml", "toml", "sh", "bash", "sql", "xml", "vue", "svelte",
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
            get_file_info,
            read_file_range,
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
        assert!(!SUPPORTED_EXTENSIONS.contains(&"docx"));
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
}
