const { helper } = require("./util");
function run(items) {
  return helper(items) + helper(items.slice(1));
}
module.exports = run;
