import { foo, Widget } from "./a";
export function main(): number {
  const w = new Widget();
  return foo(1) + foo(w.grow());
}
