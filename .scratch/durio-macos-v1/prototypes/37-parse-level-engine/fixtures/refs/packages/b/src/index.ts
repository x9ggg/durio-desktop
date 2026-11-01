import { shared } from "../../a/src/index";
import { shared as sharedViaPackage } from "pkg-a";
export const value = shared(21);
export const value2 = sharedViaPackage(2);
