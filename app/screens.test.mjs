// The built screens in Chrome. Rust is replaced by a small fake, and every reading is invented.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { chromium } from "playwright-core";
import { preview } from "vite";

let server, browser;
before(async () => {
  server = await preview({ preview: { port: 0 } });
  browser = await chromium.launch({ channel: "chrome" });
});
after(async () => {
  await browser?.close();
  await server?.close();
});

function fakeRust() {
  const pad = (n) => String(n).padStart(2, "0");
  const day = (ago) => {
    const d = new Date();
    d.setDate(d.getDate() - ago);
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  };
  const reading = (id, time, value, more) => ({ id, time, value, meter_time: null, kind: "glucose", unit: "mg/dL", manual: false, doubtful: false, ...more });
  const readings = [
    reading(3, `${day(1)} 05:50`, "101"),
    reading(2, `${day(2)} 09:00`, "102", { meter_time: `${day(2)} 01:10` }),
    reading(1, `${day(2)} 08:00`, "103"),
  ];
  window.readings = readings;
  localStorage.setItem("code-kept", "yes");
  const commands = {
    needs_code: () => false,
    has_old_history: () => false,
    meter_connected: () => true,
    load: () => readings.map((r) => ({ ...r })),
    sync: () => ({ added: 1, clock_error: null, newest: 3 }),
    write_down: ({ value, time }) => {
      if (Number(value) > 600) throw "Ese valor no parece posible.";
      readings.unshift(reading(9, time, value, { manual: true }));
      return true;
    },
    delete_manual: ({ id }) => void readings.splice(readings.findIndex((r) => r.id === id), 1),
    doubt_until: ({ time }) => {
      for (const r of readings) r.doubtful = time !== null && !r.manual && !r.meter_time && r.time <= time;
      return readings.filter((r) => r.doubtful).length;
    },
  };
  window.isTauri = true;
  window.__TAURI_INTERNALS__ = { invoke: async (name, args) => commands[name](args) };
}

async function open(t) {
  const page = await browser.newPage({ viewport: { width: 1180, height: 820 } });
  t.after(() => page.close());
  await page.addInitScript(fakeRust);
  await page.goto(server.resolvedUrls.local[0]);
  await page.getByRole("heading", { name: "Última medición" }).waitFor();
  return page;
}
const button = (page, name) => page.getByRole("button", { name, exact: true });
/** Pixels of the curve with the color of the marks. */
const marked = (page) => page.evaluate(() => {
  const canvas = document.querySelector("canvas");
  const { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
  let count = 0;
  for (let i = 0; i < data.length; i += 4) if (data[i] === 255 && data[i + 1] === 181 && data[i + 2] === 71) count++;
  return count;
});
const saved = (page) => page.evaluate(() => window.readings.length);

test("a new reading from another day says which day", async (t) => {
  const page = await open(t);
  await page.getByText(/^1 medición nueva, de las 05:50 del \d+\/\d+$/).waitFor();
});

test("writing down a reading, and deleting it after confirming", async (t) => {
  const page = await open(t);
  await button(page, "Anotar").click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Glucosa en mg/dL").fill("1040");
  await form.getByRole("button", { name: "Anotar" }).click();
  await form.getByText("Ese valor no parece posible.").waitFor();
  assert.equal(await saved(page), 3);
  await form.getByLabel("Glucosa en mg/dL").fill("104");
  await form.getByRole("button", { name: "Anotar" }).click();
  await form.waitFor({ state: "detached" });
  assert.match(await page.locator(".when").textContent(), /anotada a mano/);
  assert.match(await page.locator(".legend").textContent(), /Anotada a mano/);

  await button(page, "Cuaderno").click();
  await page.getByRole("button", { name: /Corregir la hora: 05:50/ }).click();
  assert.equal(await form.getByText("Borrar").count(), 0); // a meter reading cannot be deleted
  await form.getByRole("button", { name: "Cancelar" }).click();
  await page.getByRole("button", { name: /anotada a mano/ }).click();
  await form.getByRole("button", { name: "Borrar esta medición" }).click();
  assert.equal(await saved(page), 4);
  await form.getByRole("button", { name: "Sí, borrarla" }).click();
  await form.waitFor({ state: "detached" });
  assert.equal(await saved(page), 3);
});

test("marking doubtful times, on screen and on paper", async (t) => {
  const page = await open(t);
  await button(page, "Todo").click();
  await page.waitForTimeout(200); // let it draw
  assert.equal(await marked(page), 0);
  await button(page, "Cuaderno").click();
  const marks = page.getByRole("button", { name: /dudosa/ });
  const ask = button(page, "¿El reloj del medidor estaba mal?");
  await ask.waitFor();
  assert.equal(await marks.count(), 0);
  await ask.click();
  await button(page, "Marcar").click();
  await page.getByText("Horas dudosas: 2.").waitFor();
  assert.equal(await marks.count(), 2); // not the corrected one
  const note = page.getByText("El valor es el que dio el medidor.");
  await page.emulateMedia({ media: "print" });
  assert.deepEqual([await note.isVisible(), await ask.isVisible()], [true, false]);
  await page.emulateMedia({ media: "screen" });
  await button(page, "Curva").click();
  assert.match(await page.locator(".when").textContent(), /hora dudosa/);
  assert.match(await page.locator(".legend").textContent(), /Hora dudosa/);
  await button(page, "Todo").click();
  await page.waitForTimeout(200);
  assert.ok((await marked(page)) > 0);
  await button(page, "Cuaderno").click();
  await ask.click();
  await button(page, "Quitar las marcas").click();
  await page.getByText("No quedó ninguna hora marcada").waitFor();
  assert.equal(await marks.count(), 0);
});

test("the notebook fits every window", async (t) => {
  const page = await open(t);
  await button(page, "Cuaderno").click();
  for (const [width, height] of [[2560, 1400], [1180, 820], [1072, 1660], [861, 900], [420, 800]]) {
    await page.setViewportSize({ width, height });
    const extra = await page.evaluate(() => document.querySelector(".page").scrollWidth - document.querySelector(".page").clientWidth);
    assert.ok(extra <= 0, `${width} px wide: ${extra} px do not fit`);
  }
});

test("the curve never covers the time of the reading", async (t) => {
  const page = await open(t);
  for (const [width, height] of [[1180, 820], [1072, 1660], [420, 800]]) {
    await page.setViewportSize({ width, height });
    // Measured at once: the page moves while it appears.
    const gap = await page.evaluate(() => document.querySelector("canvas").getBoundingClientRect().top - document.querySelector(".when").getBoundingClientRect().bottom);
    assert.ok(gap >= 0, `${width} px wide: ${gap} px`);
  }
});
