// Developer benchmark. The only product entry point is endo spec --batch.
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";

const read = path => readFileSync(new URL(path, import.meta.url), "utf8");
const manifest = JSON.parse(read("manifest.json"));
const [task, limit = "1"] = process.argv.slice(2);
const tasks = Object.keys(manifest);
assert.equal(tasks.length, 17);
assert(task === "--check" || task === "all" || tasks.includes(task),
  "Pass --check, a task name, or all");
assert(Number.isSafeInteger(Number(limit)) && Number(limit) > 0, "Expected a positive round limit");
for (const id of tasks) {
  const spec = read(`tasks/${id}.md`);
  assert.equal(createHash("sha256").update(spec).digest("hex"), manifest[id].sha256, id);
}
if (task === "--check") {
  const draft = JSON.parse(read("bubblesort.spec.json"));
  assert.equal(draft.spec, read("tasks/bubblesort.md"));
  assert.equal(draft.progress.intent_hash, manifest.bubblesort.sha256);
  assert(draft.bindings.every(link => !link.review));
  console.log("17 task digests and the worked example matched");
  process.exit(0);
}

for (const id of task === "all" ? tasks : [task]) {
  let document = { spec: read(`tasks/${id}.md`) };
  for (let round = 1; round <= Number(limit); round++) {
    const start = Date.now();
    try {
      const run = spawnSync(process.env.ENDO || "endo", ["spec", "--batch"], {
        input: JSON.stringify(document), encoding: "utf8", stdio: ["pipe", "pipe", "inherit"],
        maxBuffer: 16 * 1024 * 1024,
      });
      if (run.error) throw run.error;
      assert.equal(run.status, 0, "Endo failed");
      const report = JSON.parse(run.stdout);
      assert.equal(report.document.spec, document.spec);
      assert(report.document.lean.startsWith(document.lean || ""), "Earlier code changed");
      assert(report.goals.length > 0);
      const counts = {};
      for (const {state} of report.goals) counts[state] = (counts[state] || 0) + 1;
      assert(!counts.checked || report.compiled);
      console.log(JSON.stringify({id, round, ms: Date.now() - start, counts, report}));
      if (!report.compiled || !counts.open || counts.review || counts.unchecked ||
          JSON.stringify(document) === JSON.stringify(report.document)) break;
      document = report.document;
    } catch (error) {
      console.log(JSON.stringify({id, round, error: error.message}));
      process.exitCode = 1;
      break;
    }
  }
}
