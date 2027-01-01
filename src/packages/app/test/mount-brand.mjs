import { build } from "vite";
import { dirname, join } from "node:path";

export async function mount(page, fixture) {
  const entry = join(import.meta.dirname, "brand-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "BrandFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "brand-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) => (id === entry ? fixture : null),
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
}
