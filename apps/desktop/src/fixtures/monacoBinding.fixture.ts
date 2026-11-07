import { registerHooks } from 'node:module';
import ts from 'typescript';

// 只替换浏览器 Monaco 外部依赖，执行产品 Binding 的真实 follow/回调/snapshot/selection。
registerHooks({
  resolve(specifier, context, next) {
    if (specifier === './monaco.ts' && context.parentURL?.endsWith('/monacoBinding.ts')) {
      return { url: new URL('./monaco.fixture.ts', import.meta.url).href, shortCircuit: true };
    }
    return next(specifier, context);
  },
  load(url, context, next) {
    const loaded = next(url, context);
    if (!url.endsWith('/monacoBinding.ts')) return loaded;
    return {
      ...loaded,
      format: 'module',
      source: ts.transpileModule(String(loaded.source), {
        fileName: url,
        compilerOptions: {
          target: ts.ScriptTarget.ESNext,
          module: ts.ModuleKind.ESNext,
          inlineSourceMap: true,
          inlineSources: true,
        },
      }).outputText,
    };
  },
});
export const { MonacoBinding } = await import('../monacoBinding.ts');
