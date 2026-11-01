export function foo(x: number): number {
  return x + 1;
}
export const bar = 2;
export class Widget {
  size = 1;
  grow(): number { return foo(this.size); }
}
