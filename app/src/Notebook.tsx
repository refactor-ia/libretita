import { useState } from "react";
import type { Point } from "./data";
import { clock, daysAgo, shortDay, summary, weekday } from "./format";

const MOMENTS = [{ label: "Madrugada", until: 6 }, { label: "Mañana", until: 11 }, { label: "Mediodía", until: 15 }, { label: "Tarde", until: 19 }, { label: "Noche", until: 24 }];
/** A meter whose clock runs ahead can date a reading tomorrow: it goes with today, where it can be corrected. */
const dayOf = (p: Point) => Math.max(0, daysAgo(p.at));
const momentOf = (p: Point) => MOMENTS.findIndex((m) => p.at.getHours() < m.until);

/** One page per week, like the paper notebook a doctor asks for. */
export function Notebook({ all, onEdit, onDoubt }: { all: Point[]; onEdit?: (point: Point) => void; onDoubt?: () => void }) {
  const weekOf = (p: Point) => Math.floor(dayOf(p) / 7);
  const [week, setWeek] = useState(() => weekOf(all[all.length - 1]));
  const oldest = weekOf(all[0]);
  const page = all.filter((p) => weekOf(p) === week);
  const days = Array.from({ length: 7 }, (_, i) => {
    const day = new Date();
    day.setDate(day.getDate() - week * 7 - (6 - i)); // written from top to bottom, like on paper
    return day;
  });
  const columns = MOMENTS.map((m, i) => ({ ...m, i })).filter((m) => m.i > 0 || page.some((p) => momentOf(p) === 0));
  const stats = page.length ? summary(page.map((p) => p.value)) : null;
  const unit = <small>{all[0].unit}</small>;
  return (
    <main className="notebook">
      <aside>
        <h1>{week === 0 ? "Esta semana." : week === 1 ? "La semana pasada." : `Hace ${week} semanas.`}</h1>
        <p>{shortDay(days[0])} al {shortDay(days[6])}</p>
        <div className="turn">
          <button aria-label="Semana anterior" disabled={week >= oldest} onClick={() => setWeek(week + 1)}>←</button>
          <button aria-label="Semana siguiente" disabled={week === 0} onClick={() => setWeek(week - 1)}>→</button>
        </div>
        {stats && (
          <dl>
            <div><dt>Promedio de la semana</dt><dd>{stats.average}{unit}</dd></div>
            <div><dt>Más baja</dt><dd>{stats.low}{unit}</dd></div>
            <div><dt>Más alta</dt><dd>{stats.high}{unit}</dd></div>
          </dl>
        )}
      </aside>
      <div className="page" tabIndex={0} role="region" aria-label="Mediciones de la semana">
        <table key={week}>
          <thead><tr><th scope="col">Día</th>{columns.map((c) => <th scope="col" key={c.i}>{c.label}</th>)}</tr></thead>
          <tbody>
            {days.map((day, i) => (
              <tr key={i} className={page.some((p) => dayOf(p) === daysAgo(day)) ? "" : "nothing"} style={{ animationDelay: `${i * 45}ms` }}>
                <th scope="row"><b>{daysAgo(day) === 0 ? "Hoy" : weekday(day)}</b>{shortDay(day)}</th>
                {columns.map((c) => {
                  const cell = page.filter((p) => dayOf(p) === daysAgo(day) && momentOf(p) === c.i);
                  return <td key={c.i} data-moment={c.label} className={cell.length ? "" : "nothing"}>{cell.length ? cell.map((p, k) => <span key={k}><strong>{p.value}</strong>
                    {onEdit ? <button className="time" aria-label={`Corregir la hora: ${clock(p.at)}${p.manual ? ", anotada a mano" : ""}${p.doubtful ? ", dudosa" : ""}${p.meterTime ? ", corregida" : ""}`} onClick={() => onEdit(p)}><time>{clock(p.at)}{p.meterTime && "*"}{p.doubtful && " ?"}{p.manual && " ✎"}</time></button> : <time>{clock(p.at)}{p.doubtful && " ?"}{p.manual && " ✎"}</time>}</span>) : <i>sin medir</i>}</td>;
                })}
              </tr>
            ))}
          </tbody>
        </table>
        {page.some((p) => p.doubtful) && <p className="footnote">? Hora dudosa: el reloj del medidor pudo estar mal. El valor es el que dio el medidor.</p>}
        {page.some((p) => p.manual) && <p className="footnote">✎ Anotada a mano.</p>}
        {onDoubt && <p className="footnote no-print"><button className="link" onClick={onDoubt}>¿El reloj del medidor estaba mal?</button></p>}
        {page.some((p) => p.meterTime) && <p className="footnote">* Hora corregida por vos.</p>}
      </div>
    </main>
  );
}
