import { strict as assert } from "node:assert";
import { parseBulkRules } from "./bulkRules";

const pasted = [
  "cuba ernets -> Kubernetes",
  "  post gress → PostgreSQL ",
  "jay son => JSON",
  "react\tReact",
  "",
  "no separator here",
  "um -> ",
  "Cuba Ernets -> K8s",
  "readies -> Redis",
].join("\n");

const { rules, skipped } = parseBulkRules(pasted, [
  { from: "Readies", to: "Redis" },
]);
assert.deepEqual(rules, [
  { from: "cuba ernets", to: "Kubernetes" },
  { from: "post gress", to: "PostgreSQL" },
  { from: "jay son", to: "JSON" },
  { from: "react", to: "React" },
  // An empty right side drops the phrase, as in the form.
  { from: "um", to: "" },
]);
// No separator, a repeat in the paste and an existing rule.
assert.equal(skipped, 3);

assert.deepEqual(parseBulkRules("", []), { rules: [], skipped: 0 });
assert.deepEqual(parseBulkRules("a\r\nb -> B\r\n", []), {
  rules: [{ from: "b", to: "B" }],
  skipped: 1,
});

console.log("bulkRules tests passed");
