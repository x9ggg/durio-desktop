// 只读快捷键参考清单（票 167；遵循原型 28 初版不支持自定义快捷键的决议）。
// 每条条目均直接对应仓库内真实键盘处理器与 `workbenchCommandView.ts` 注册表，并由 `settings.test.ts` 逐项审计防漂移。
import type { WorkbenchCommandId } from '../workbenchCommandView.ts';

export type ShortcutCategoryId = 'global' | 'editor' | 'fileTree' | 'navigation';

export type ShortcutReferenceItem = {
  readonly id: string;
  readonly keys: string;
  readonly action: string;
  readonly scope: string;
  readonly commandId?: WorkbenchCommandId;
  readonly sourceFile: string;
};

export type ShortcutGroup = {
  readonly id: ShortcutCategoryId;
  readonly title: string;
  readonly description: string;
  readonly items: readonly ShortcutReferenceItem[];
};

export const SHORTCUTS_READONLY_NOTICE =
  '快捷键清单当前为只读参考（暂不支持自定义改键），全部条目与工作台实际按键处理器及命令面板注册表保持一致。';

export const SHORTCUT_GROUPS: readonly ShortcutGroup[] = [
  {
    id: 'global',
    title: '全局与快速打开',
    description: '在工作台各视图与输入框聚焦时均可触发的全局入口与对话取消行为。',
    items: [
      {
        id: 'quick-open-files',
        keys: '⌘P',
        action: '快速打开文件（输入 # 切换项目，输入 > 执行工作台命令）',
        scope: '全局（无阻塞模态框时）',
        commandId: 'quickOpen.files',
        sourceFile: 'searchView.ts',
      },
      {
        id: 'quick-open-commands',
        keys: '⌘⇧P',
        action: '打开工作台命令面板（> 模式，检索全部 23 条命令）',
        scope: '全局（无阻塞模态框时）',
        sourceFile: 'searchView.ts',
      },
      {
        id: 'quick-open-projects',
        keys: '#',
        action: '切换至活动项目快速切换模式',
        scope: '快速打开输入框内',
        commandId: 'quickOpen.projects',
        sourceFile: 'FilesPanel.tsx',
      },
      {
        id: 'quick-open-nav',
        keys: '↑ / ↓',
        action: '在可用候选文件、项目或命令间上下移动（自动跳过不可用项）',
        scope: '快速打开列表',
        sourceFile: 'FilesPanel.tsx',
      },
      {
        id: 'escape-cancel',
        keys: 'Esc',
        action: '关闭当前对话框或弹出面板并返回原焦点；在文件树中取消多选',
        scope: '对话框 / 快速打开 / 文件树',
        sourceFile: 'ui/Dialog.tsx',
      },
    ],
  },
  {
    id: 'editor',
    title: '编辑器',
    description: '焦点位于 Monaco 编辑器内时的文件保存按键。',
    items: [
      {
        id: 'editor-save',
        keys: '⌘S',
        action: '保存当前可编辑文件到磁盘',
        scope: '编辑器',
        commandId: 'editor.save',
        sourceFile: 'monacoBinding.ts',
      },
    ],
  },
  {
    id: 'fileTree',
    title: '文件树',
    description: '焦点位于文件树列表时的目录导航、多选与文件操作按键。',
    items: [
      {
        id: 'tree-move',
        keys: '↑ / ↓',
        action: '上下移动选中项（配合 ⇧ 连续多选，配合 ⌘ 仅移动焦点）',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-expand',
        keys: '← / →',
        action: '折叠或展开目录，或在父子目录项之间跳转',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-open',
        keys: 'Enter',
        action: '打开选中文件，或展开 / 折叠当前目录',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-toggle-select',
        keys: 'Space',
        action: '切换当前焦点项的多选状态',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-rename',
        keys: 'F2',
        action: '重命名当前选中的单个文件或目录',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-select-all',
        keys: '⌘A',
        action: '全选当前工作目录中的可见条目',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-move-items',
        keys: '⌘⇧M',
        action: '打开目标目录选择器以移动所选文件或目录',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
      {
        id: 'tree-trash',
        keys: 'Delete / ⌫',
        action: '将所选条目移至废纸篓（经确认对话框）',
        scope: '文件树',
        sourceFile: 'fileTreeView.ts',
      },
    ],
  },
  {
    id: 'navigation',
    title: '设置与分段控件导航',
    description: '标准键盘无障碍导航，便于纯键盘切换分组与分段选项。',
    items: [
      {
        id: 'settings-nav-keys',
        keys: '↑ / ↓ · Home / End',
        action: '在设置左侧分组导航中循环切换分组或跳至首尾分组',
        scope: '设置分组导航',
        sourceFile: 'settings/settingsModel.ts',
      },
      {
        id: 'segmented-nav-keys',
        keys: '← / → · Home / End',
        action: '在主题切换等分段控件中切换选项（自动跳过禁用项）',
        scope: '分段控件',
        sourceFile: 'ui/segmentedNav.ts',
      },
    ],
  },
];

export function allShortcutItems(): readonly ShortcutReferenceItem[] {
  return SHORTCUT_GROUPS.flatMap((group) => group.items);
}
