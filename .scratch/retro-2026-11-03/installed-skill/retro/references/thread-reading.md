# Compact thread reading

Use the project's existing current-state entry first. Read history for a specific missing request, decision, result or authorization; a full replay is not the default.

If `package.json` exposes `thread:summary`, load its tested projector once in `functions.exec`, then apply it to each tool result before calling `text`. For example, with the repository as cwd:

```javascript
const loaded = await tools.exec_command({
  cmd: "pnpm --silent thread:summary --function",
  max_output_tokens: 6000,
});
if (loaded.exit_code !== 0) throw new Error("thread projector failed to load");
// Evaluate only the trusted local helper's source, never a chat message or tool payload.
const summarize = Function(`"use strict"; return (${loaded.output});`)();
const result = await tools.mcp__codex_app__read_thread({
  threadId: "THE_EXACT_THREAD_ID",
  turnLimit: 2,
  includeOutputs: false,
  maxOutputCharsPerItem: 600,
});
text(summarize(result));
```

Without that helper, use a small inline projection with the same boundaries: check `isError` before parsing, validate the returned `thread`/`turns`/`page` shape, retain only relevant message types, and cap the whole serialized result. Keep identifiers and cursors exact; report truncation instead of treating omitted material as reviewed. An error response is not a success payload, and a successful empty or partial page is not proof that an event never happened.

Follow a returned cursor only when the needed evidence predates the page. Request command outputs only for an identified command or turn. Avoid printing raw responses, tool declarations or command bodies while locating the relevant turn.
