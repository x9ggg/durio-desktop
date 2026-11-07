// Monaco 的随包装配（票 50）：worker 由 Vite 打包为同源 module worker（票 30 已证明 tauri:// 下可用，
// CSP 不需要 blob:／data:）；TS／JS 只做编辑器本地诊断，忽略模块解析类错误（票 22「TS 诊断」）。
import * as monaco from 'monaco-editor';
import { IBulkEditService } from 'monaco-editor/editor/browser/services/bulkEditService.js';
import { StandaloneServices } from 'monaco-editor/editor/standalone/browser/standaloneServices.js';
import EditorWorker from 'monaco-editor/editor/editor.worker.js?worker';
import CssWorker from 'monaco-editor/language/css/css.worker.js?worker';
import HtmlWorker from 'monaco-editor/language/html/html.worker.js?worker';
import JsonWorker from 'monaco-editor/language/json/json.worker.js?worker';
import TsWorker from 'monaco-editor/language/typescript/ts.worker.js?worker';

const WORKERS: Record<string, new () => Worker> = {
  typescript: TsWorker,
  javascript: TsWorker,
  json: JsonWorker,
  css: CssWorker,
  scss: CssWorker,
  less: CssWorker,
  html: HtmlWorker,
  handlebars: HtmlWorker,
  razor: HtmlWorker,
};

self.MonacoEnvironment = {
  getWorker: (_id: string, label: string) => new (WORKERS[label] ?? EditorWorker)(),
};

/**
 * 编辑器只看到打开的缓冲，看不到项目的依赖与配置：找不到模块、声明文件或 JSX 运行时不是文件本身的错误，
 * 不显示；项目级类型检查结果来自验证命令。
 */
const MODULE_RESOLUTION_CODES = [2307, 2306, 2688, 2792, 2875, 7016];

for (const defaults of [monaco.typescript.typescriptDefaults, monaco.typescript.javascriptDefaults]) {
  defaults.setCompilerOptions({
    target: monaco.typescript.ScriptTarget.ESNext,
    module: monaco.typescript.ModuleKind.ESNext,
    moduleResolution: monaco.typescript.ModuleResolutionKind.NodeJs,
    jsx: monaco.typescript.JsxEmit.ReactJSX,
    allowJs: true,
    allowNonTsExtensions: true,
    esModuleInterop: true,
  });
  defaults.setDiagnosticsOptions({
    noSemanticValidation: false,
    noSyntaxValidation: false,
    diagnosticCodesToIgnore: MODULE_RESOLUTION_CODES,
  });
}

export { monaco };
export const workspaceEdits = () => StandaloneServices.get(IBulkEditService);
