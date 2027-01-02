import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  offline: true,
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("hook activity keeps a quiet thread visible and clears without a new message", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "session-activity-fixture.jsx");
  const [bundle] = await build({
    root: dirname(import.meta.dirname),
    configFile: false,
    logLevel: "error",
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    build: {
      write: false,
      lib: { entry, name: "SessionActivityFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "session-activity-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
      import React from "react";
      import {createRoot} from "react-dom/client";
      import {session,snapshotWith} from "@agent-hud/protocol/test-fixtures";
      import {SourceSessions} from "../src/panel/SessionsSection";
      const root=createRoot(document.body);
      window.paint=(state)=>{
        const sessions=Array.from({length:5},(_,i)=>session("history "+i,{state:"waiting"}));
        sessions.push(session("Project",{hookActivity:state?{state:null,children:[{id:"worker",name:"Build",state}]}:undefined}));
        root.render(<div style={{width:300,fontFamily:"system-ui"}}><SourceSessions light snapshot={snapshotWith({sessions})} Logo={()=>null} onStats={()=>{}} /></div>);
      }
      window.paint("running");
    `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const project = page.getByRole("button").filter({ hasText: "Project" });
  await expect(project).toContainText("Running");
  await expect(project).toHaveAttribute("title", /Build · Running/);
  await expect(page.getByText("history 4")).toHaveCount(0);
  await page.evaluate(() => window.paint("waiting"));
  await expect(project).toContainText("Waiting for an answer");
  expect(await project.evaluate((e) => e.scrollWidth <= e.clientWidth)).toBe(
    true,
  );
  await page.evaluate(() => window.paint(null));
  await expect(project).toHaveCount(0);
  await expect(page.getByText("history 4")).toBeVisible();
});
