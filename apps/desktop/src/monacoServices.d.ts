// Monaco 0.57 exports these modules without declarations. Durio uses only the existing
// workspace-edit service instance, with the small surface typed in editorBulkEdits.ts.
declare module 'monaco-editor/editor/browser/services/bulkEditService.js' {
  export const IBulkEditService: (target: object, key: string | undefined, index: number) => void;
}

declare module 'monaco-editor/editor/standalone/browser/standaloneServices.js' {
  export const StandaloneServices: {
    get(
      id: typeof import('monaco-editor/editor/browser/services/bulkEditService.js').IBulkEditService,
    ): import('./editorBulkEdits.ts').WorkspaceEdits;
  };
}
