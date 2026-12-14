// When something happened, to the minute, as History writes it: `11-28 21:43`, the year in front
// for another year's.

export function clock(at: number, now: number): string {
  const date = new Date(at);
  const pad = (value: number) => String(value).padStart(2, "0");
  const year = date.getFullYear() === new Date(now).getFullYear() ? "" : `${date.getFullYear()}-`;
  return `${year}${date.getMonth() + 1}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
