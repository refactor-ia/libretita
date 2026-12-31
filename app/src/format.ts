const format = (options: Intl.DateTimeFormatOptions) => {
  const formatter = new Intl.DateTimeFormat("es", options);
  return (date: Date) => {
    const text = formatter.format(date);
    return text[0].toUpperCase() + text.slice(1);
  };
};
export const clock = format({ hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
export const longDay = format({ weekday: "long", day: "numeric", month: "long" });
export const weekday = format({ weekday: "long" });
export const shortDay = format({ day: "numeric", month: "short" });

/** Whole calendar days between a date and today. */
export function daysAgo(date: Date) {
  const start = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  return (start(new Date()) - start(date)) / 86_400_000;
}

export const summary = (values: number[]) => ({
  average: Math.round(values.reduce((a, b) => a + b, 0) / values.length),
  low: Math.min(...values),
  high: Math.max(...values),
});
