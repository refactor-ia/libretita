import { invoke, isTauri } from "@tauri-apps/api/core";

export type Reading = { id: number; time: string; meter_time: string | null; kind: string; value: string; unit: string; manual: boolean; doubtful: boolean };
export type Point = { id: number; at: Date; meterTime: string | null; value: number; unit: string; manual: boolean; doubtful: boolean };

export const inApp = isTauri();
export const api = {
  load: () => invoke<Reading[]>("load"),
  meterConnected: () => invoke<boolean>("meter_connected"),
  sync: () => invoke<{ added: number; clock_error: number | null; newest: number | null }>("sync"),
  writeDown: (value: string, time: string) => invoke<boolean>("write_down", { value, time }),
  doubtUntil: (time: string | null) => invoke<number>("doubt_until", { time }),
  deleteManual: (id: number) => invoke<void>("delete_manual", { id }),
  fixTime: (id: number, time: string | null) => invoke<void>("fix_time", { id, time }),
  hasOldHistory: () => invoke<boolean>("has_old_history"),
  importOldHistory: () => invoke<number>("import_old_history"),
  exportCsv: () => invoke<boolean>("export"),
  needsCode: () => invoke<boolean>("needs_code"),
  recoveryCode: () => invoke<string>("recovery_code"),
  recover: (code: string) => invoke<void>("recover", { code }),
  saveBackup: () => invoke<boolean>("save_backup"),
  restoreBackup: (code: string) => invoke<number | null>("restore_backup", { code }),
};

/** Oldest first. Control solution tests the meter, not the person, so it is left out. */
export function points(readings: Reading[]): Point[] {
  return readings
    .filter((r) => r.kind === "glucose")
    .map((r) => ({ id: r.id, meterTime: r.meter_time, at: new Date(r.time.replace(" ", "T")), value: Number(r.value), unit: r.unit, manual: r.manual, doubtful: r.doubtful }))
    .reverse();
}

/** Invented readings for the example. They are never saved. */
export function example(): Reading[] {
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const readings: Reading[] = [];
  for (let day = 0; day < 90; day++) {
    for (const [hour, base] of [[5, 92], [7, 98], [9, 131], [13, 128], [17, 108], [21, 134]]) {
      if (random() < (hour === 5 || hour === 9 ? 0.75 : 0.3)) continue;
      const at = new Date();
      at.setDate(at.getDate() - day);
      at.setHours(hour, Math.floor(random() * 60), 0, 0);
      if (at > new Date()) continue;
      const value = Math.round(base + 10 * Math.sin(day / 9) + (random() + random() - 1) * 26);
      const two = (n: number) => String(n).padStart(2, "0");
      const date = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
      readings.push({ id: readings.length, meter_time: null, time: `${date} ${two(at.getHours())}:${two(at.getMinutes())}`, kind: "glucose", value: String(value), unit: "mg/dL", manual: hour === 9, doubtful: false });
    }
  }
  return readings.sort((a, b) => (a.time < b.time ? 1 : -1));
}
