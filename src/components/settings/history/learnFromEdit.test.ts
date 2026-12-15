import { strict as assert } from "node:assert";
import { suggestCustomWords, suggestReplacements } from "./learnFromEdit";

// A misheard phrase becomes one rule.
assert.deepEqual(
  suggestReplacements(
    "Deploy the cuba ernets cluster tonight.",
    "Deploy the Kubernetes cluster tonight.",
    [],
  ),
  [{ from: "cuba ernets", to: "Kubernetes" }],
);

// Punctuation changes, added words and deleted words teach nothing.
assert.deepEqual(
  suggestReplacements("Lunch at noon", "Lunch at noon, please.", []),
  [],
);
assert.deepEqual(
  suggestReplacements("I really think so.", "I think so.", []),
  [],
);

// Capitalizing a sentence start is not a word to learn; a brand's case is.
assert.deepEqual(suggestReplacements("the plan", "The plan", []), []);
assert.deepEqual(
  suggestReplacements("Push it to github today", "Push it to GitHub today", []),
  [{ from: "github", to: "GitHub" }],
);

// Two separate fixes, and a rewrite longer than four words is skipped.
assert.deepEqual(
  suggestReplacements(
    "Ask jon about the react native build",
    "Ask John about the React Native build",
    [],
  ),
  [
    { from: "jon", to: "John" },
    { from: "react native", to: "React Native" },
  ],
);
assert.deepEqual(
  suggestReplacements(
    "one two three four five six",
    "alpha beta gamma delta epsilon zeta",
    [],
  ),
  [],
);

// A phrase that already has a rule is not offered again (case ignored).
assert.deepEqual(
  suggestReplacements("Use post gress now", "Use Postgres now", [
    { from: "Post Gress", to: "PostgreSQL" },
  ]),
  [],
);

// The same fix twice in one edit is offered once.
assert.deepEqual(suggestReplacements("jon and jon", "John and John", []), [
  { from: "jon", to: "John" },
]);

// A name or term written over a mishearing is offered as a Custom Word.
assert.deepEqual(
  suggestCustomWords(
    "Cache it in readies first.",
    "Cache it in Redis first.",
    [],
  ),
  ["Redis"],
);
assert.deepEqual(
  suggestCustomWords(
    "Send it to akshit and jon",
    "Send it to Akshat and John",
    [],
  ),
  ["Akshat", "John"],
);
assert.deepEqual(
  suggestCustomWords(
    "Deploy the cuba ernets cluster on react native.",
    "Deploy the Kubernetes cluster on React Native.",
    [],
  ),
  ["Kubernetes", "React Native"],
);
assert.deepEqual(
  suggestCustomWords("Push it to github", "Push it to GitHub", []),
  ["GitHub"],
);
assert.deepEqual(
  suggestCustomWords("Ask Ukshut to run alama", "Ask Akshat to run Ollama", []),
  ["Akshat", "Ollama"],
);

// Lowercase words, other-sounding swaps, sentence starts, long phrases and
// words already known are not offered.
assert.deepEqual(
  suggestCustomWords(
    "Deploy the cluster tonight",
    "Deploy the cluster at noon",
    [],
  ),
  [],
);
assert.deepEqual(suggestCustomWords("Leave tonight", "Leave to Tokyo", []), []);
assert.deepEqual(
  suggestCustomWords("Ask Bob about it", "Ask Sarah about it", []),
  [],
);
assert.deepEqual(
  suggestCustomWords("Done. There plan works.", "Done. Their plan works.", []),
  [],
);
assert.deepEqual(
  suggestCustomWords("use the new api", "use the New York Times API", []),
  [],
);
assert.deepEqual(
  suggestCustomWords("Cache it in readies", "Cache it in Redis", ["redis"]),
  [],
);

console.log("learnFromEdit tests passed");
