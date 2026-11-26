declare module "mammoth/mammoth.browser.js" {
  type MammothResult = { value: string; messages: Array<{ type: string; message: string }> };
  type ImageConverter = unknown;
  const mammoth: {
    convertToHtml(input: { arrayBuffer: ArrayBuffer }, options?: {
      styleMap?: string[];
      convertImage?: ImageConverter;
    }): Promise<MammothResult>;
    images: { dataUri: ImageConverter };
  };
  export default mammoth;
}
