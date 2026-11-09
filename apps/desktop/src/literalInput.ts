/**
 * 字面量输入（命令、路径、文件名、搜索模式）原样提交：macOS WKWebView 只在元素 spellcheck 为 false 时
 * 跳过智能破折号／引号、自动更正与文本替换（WebCore Editor::isSpellCheckingEnabledFor），否则 `--` 会变成「—」、
 * 「src」会变成「Source」。autoCorrect／autoCapitalize 对其他平台同样关闭。自然语言输入不用它。
 */
export const LITERAL = { autoCapitalize: 'off', autoCorrect: 'off', spellCheck: false } as const;
