import { useEffect, useRef, useState } from "react";
import type { Point } from "./data";
import { clock, daysAgo, longDay, summary } from "./format";

const PERIODS = [{ days: 7, label: "7 días" }, { days: 14, label: "14 días" }, { days: 30, label: "30 días" }, { days: 0, label: "Todo" }];
const SIDE = 40;

/** The curve goes exactly through every reading; only the decorative echoes below it move. */
export function River({ all, light }: { all: Point[]; light: boolean }) {
  const within = (days: number) => (days ? all.filter((p) => daysAgo(p.at) < days) : all);
  const [days, setDays] = useState(() => PERIODS.find((p) => p.days && within(p.days).length > 3)?.days ?? 0);
  const data = within(days);
  const [picked, setPicked] = useState<number | null>(null);
  const index = picked === null ? data.length - 1 : Math.min(picked, data.length - 1);
  const canvas = useRef<HTMLCanvasElement>(null);
  const x = (p: Point, width: number) => {
    const [from, to] = [data[0].at.getTime(), data[data.length - 1].at.getTime()];
    return to === from ? width / 2 : SIDE + ((p.at.getTime() - from) / (to - from)) * (width - 2 * SIDE);
  };

  useEffect(() => {
    if (!data.length) return;
    const element = canvas.current!;
    const pen = element.getContext("2d")!;
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const { low, high } = summary(data.map((p) => p.value));
    const span = Math.max(high - low, 40);
    let request = 0;

    function draw(time: number) {
      const [scale, width, height] = [devicePixelRatio, element.clientWidth, element.clientHeight];
      if (element.width !== Math.round(width * scale) || element.height !== Math.round(height * scale)) {
        element.width = Math.round(width * scale);
        element.height = Math.round(height * scale);
      }
      pen.setTransform(scale, 0, 0, scale, 0, 0);
      pen.clearRect(0, 0, width, height);
      const y = (value: number) => height * 0.72 - ((value - low) / span) * (height * 0.6);
      const trace = (echo: number) => {
        const drift = (k: number) => echo * 17 + (calm ? 0 : Math.sin(time / 1400 + k * 0.7 + echo) * echo * 1.6);
        pen.beginPath();
        data.forEach((p, k) => {
          const [px, py] = [x(p, width), y(p.value) + drift(k)];
          if (!k) return pen.moveTo(px, py);
          const before = data[k - 1];
          const middle = (x(before, width) + px) / 2;
          pen.bezierCurveTo(middle, y(before.value) + drift(k - 1), middle, py, px, py);
        });
      };
      for (let echo = 7; echo > 0; echo--) {
        trace(echo);
        pen.strokeStyle = `rgba(${113 + echo * 6}, ${39 + echo * 10}, 255, ${0.34 - echo * 0.038})`;
        pen.lineWidth = 1.4;
        pen.stroke();
      }
      trace(0);
      pen.lineTo(x(data[data.length - 1], width), height);
      pen.lineTo(x(data[0], width), height);
      const fill = pen.createLinearGradient(0, 0, 0, height);
      fill.addColorStop(0, `rgba(113, 39, 255, ${light ? 0.35 : 0.55})`);
      fill.addColorStop(1, "rgba(113, 39, 255, 0)");
      pen.fillStyle = fill;
      pen.fill();
      trace(0);
      pen.shadowColor = "#7127ff";
      pen.shadowBlur = light ? 0 : 26;
      pen.strokeStyle = light ? "#7127ff" : "#cbb3ff";
      pen.lineWidth = 3;
      pen.stroke();
      pen.shadowBlur = 0;

      // Without selecting anything: a ring for a doubtful time, a dot for a reading written by hand.
      for (const p of data) {
        if (!p.doubtful && !p.manual) continue;
        pen.beginPath();
        pen.arc(x(p, width), y(p.value), 5, 0, 7);
        pen.strokeStyle = light ? "#7a4a00" : "#ffb547";
        pen.fillStyle = p.manual ? pen.strokeStyle : light ? "#f2effa" : "#0b0714";
        pen.lineWidth = 2;
        pen.fill();
        pen.stroke();
      }

      const [px, py] = [x(data[index], width), y(data[index].value)];
      pen.strokeStyle = light ? "rgba(11, 7, 20, .35)" : "rgba(255, 255, 255, .35)";
      pen.lineWidth = 1;
      pen.beginPath();
      pen.moveTo(px, py);
      pen.lineTo(px, height);
      pen.stroke();
      pen.beginPath();
      pen.arc(px, py, 9, 0, 7);
      pen.fillStyle = light ? "#0b0714" : "#fff";
      pen.shadowColor = "#a77dff";
      pen.shadowBlur = 30;
      pen.fill();
      pen.shadowBlur = 0;
      if (!calm) request = requestAnimationFrame(draw);
    }
    request = requestAnimationFrame(draw);
    const redraw = () => calm && requestAnimationFrame(draw);
    addEventListener("resize", redraw);
    return () => {
      cancelAnimationFrame(request);
      removeEventListener("resize", redraw);
    };
  }, [data.length, days, index, light, all]);

  const periods = (
    <div className="switch" role="group" aria-label="Período">
      {PERIODS.map((p) => (
        <button key={p.days} aria-pressed={p.days === days} onClick={() => { setDays(p.days); setPicked(null); }}>{p.label}</button>
      ))}
    </div>
  );
  if (!data.length) return <main className="river empty"><p>No hay mediciones en este período.</p>{periods}</main>;

  const point = data[index];
  const stats = summary(data.map((p) => p.value));
  const day = daysAgo(point.at);
  const spoken = `${longDay(point.at)} a las ${clock(point.at)}${point.manual ? ", anotada a mano" : ""}${point.doubtful ? ", hora dudosa" : ""}`;
  function follow(event: React.PointerEvent<HTMLCanvasElement>) {
    const [at, width] = [event.nativeEvent.offsetX, event.currentTarget.clientWidth];
    const far = (p: Point) => Math.abs(x(p, width) - at);
    setPicked(data.reduce((best, p, k) => (far(p) < far(data[best]) ? k : best), 0));
  }
  return (
    <main className="river">
      <div className="now">
        <h1>{point === all[all.length - 1] ? "Última medición" : "Medición anterior"}</h1>
        <p className="huge">{point.value}</p>
        <p className="when">{day === 0 ? "Hoy" : day === 1 ? "Ayer" : longDay(point.at)} <span>a las {clock(point.at)} · {point.unit}{point.manual && " · anotada a mano ✎"}{point.doubtful && " · hora dudosa"}</span></p>
      </div>
      <canvas ref={canvas} tabIndex={0} role="slider" aria-label="Recorré tus mediciones con las flechas" aria-valuemin={1} aria-valuemax={data.length}
        aria-valuenow={index + 1} aria-valuetext={`${point.value} ${point.unit}, ${spoken}`} onPointerMove={follow} onPointerLeave={() => setPicked(null)}
        onKeyDown={(event) => {
          const move = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
          if (!move) return;
          event.preventDefault();
          setPicked(Math.max(0, Math.min(data.length - 1, index + move)));
        }} />
      {data.some((p) => p.doubtful || p.manual) && (
        <p className="legend">
          {data.some((p) => p.doubtful) && <span><i className="ring" />Hora dudosa</span>}
          {data.some((p) => p.manual) && <span><i />Anotada a mano</span>}
        </p>
      )}
      <div className="facts">
        <p><strong>{stats.average}</strong>Promedio</p>
        <p><strong>{stats.low}</strong>Más baja</p>
        <p><strong>{stats.high}</strong>Más alta</p>
        <p><strong>{data.length}</strong>{data.length === 1 ? "Medición" : "Mediciones"}</p>
        {periods}
      </div>
    </main>
  );
}
