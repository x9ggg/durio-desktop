function foo(): string {
  return "local";
}
export const same = foo();
export const biggest = Math.max(1, 2);
export default foo;
