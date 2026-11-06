/** Code editors and terminals share the bundled font selected by the design token. */
export function codeFont(): string {
  return getComputedStyle(document.documentElement).getPropertyValue('--font-mono').trim();
}
