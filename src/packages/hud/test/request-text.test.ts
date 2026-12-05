import { test } from "node:test";
import assert from "node:assert/strict";
import { commandOf, requestText } from "../src/permissions/request-text.ts";

test("a card shows the command alone where the input is the tool's fields", () => {
  const input =
    '{"CommandLine":"echo hello","WaitMsBeforeAsync":5000,"toolSummary":"Print"}';
  assert.equal(requestText({ detail: null, input }), "echo hello");
  assert.equal(
    commandOf('{"command":["bash","-lc","ls -la"]}'),
    "bash -lc ls -la",
  );
  assert.equal(commandOf('{"command":"npm test","timeout":1}'), "npm test");
});

test("the agent's own detail comes first, and other input stays as it is", () => {
  assert.equal(
    requestText({ detail: "Run the tests", input: '{"command":"npm test"}' }),
    "Run the tests",
  );
  assert.equal(
    requestText({ detail: null, input: "rm -rf build" }),
    "rm -rf build",
  );
  const fields = '{"file_path":"/tmp/a.txt"}';
  assert.equal(requestText({ detail: null, input: fields }), fields);
  assert.equal(requestText({ detail: null, input: "{not json" }), "{not json");
  assert.equal(requestText({ detail: null, input: "" }), undefined);
});
