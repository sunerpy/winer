// The ability card's radar, drawn as an SVG: seven axes clockwise from the top, rings at 25, 50, 75
// and 100, the sample's average as a dashed grey polygon under the player's in the accent. Each
// axis' label carries both places, the player's in the result tones where it stands apart (never
// on an axis that says how one plays rather than how well), and on hover the figures they were
// placed from. A screen reader hears the text alternative the card gives, the seven values in
// words.
import { cx } from "../lib/cx";
import { PLACE_GAP } from "../lib/ability";

export interface RadarAxis {
  label: string;
  /** 0–100. */
  value: number;
  /** 0–100. */
  average: number;
  /** The figures behind both places, shown on hover (`输出 812/分 · 样本平均 784`). */
  hint?: string;
  /** An axis of how one plays, not how well: its place is never toned as better or worse. */
  neutral?: boolean;
}

const WIDTH = 390;
const HEIGHT = 300;
const CX = WIDTH / 2;
const CY = HEIGHT / 2 + 8;
const RADIUS = Math.min(WIDTH, HEIGHT) / 2 - 52;
const RINGS = [25, 50, 75, 100];

export function Radar({
  axes,
  label,
  className,
}: {
  axes: readonly RadarAxis[];
  /** The text alternative: every axis with both values. */
  label: string;
  className?: string;
}) {
  const count = axes.length;
  const point = (index: number, value: number): [number, number] => {
    const angle = -Math.PI / 2 + (index * 2 * Math.PI) / count;
    const reach = (RADIUS * Math.max(0, Math.min(value, 122))) / 100;
    return [CX + Math.cos(angle) * reach, CY + Math.sin(angle) * reach];
  };
  const polygon = (values: readonly number[]) =>
    values
      .map((value, index) =>
        point(index, value)
          .map((at) => at.toFixed(1))
          .join(","),
      )
      .join(" ");
  return (
    <svg
      role="img"
      aria-label={label}
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      className={cx("block h-auto w-full max-w-[390px] overflow-visible", className)}
    >
      {RINGS.map((ring) => (
        <polygon
          key={ring}
          points={polygon(axes.map(() => ring))}
          strokeWidth={1}
          className={cx("fill-none", ring === 100 ? "stroke-border-strong" : "stroke-border")}
        />
      ))}
      {axes.map((axis, index) => {
        const [x, y] = point(index, 100);
        return (
          <line
            key={axis.label}
            x1={CX}
            y1={CY}
            x2={x.toFixed(1)}
            y2={y.toFixed(1)}
            className="stroke-border"
          />
        );
      })}
      <polygon
        points={polygon(axes.map((axis) => axis.average))}
        strokeWidth={1.5}
        strokeDasharray="4 3"
        strokeLinejoin="round"
        className="fill-fg-subtle/10 stroke-fg-subtle"
      />
      <polygon
        points={polygon(axes.map((axis) => axis.value))}
        strokeWidth={2}
        strokeLinejoin="round"
        className="fill-accent/30 stroke-accent"
      />
      {axes.map((axis, index) => {
        const [x, y] = point(index, axis.value);
        return (
          <circle
            key={axis.label}
            cx={x.toFixed(1)}
            cy={y.toFixed(1)}
            r={2.6}
            className="fill-accent"
          />
        );
      })}
      {axes.map((axis, index) => {
        const [x, y] = point(index, 122);
        const anchor = Math.abs(x - CX) < 6 ? "middle" : x > CX ? "start" : "end";
        const gap = axis.neutral ? 0 : axis.value - axis.average;
        const tone = gap >= PLACE_GAP ? "fill-win" : gap <= -PLACE_GAP ? "fill-loss" : "fill-fg";
        return (
          <g key={axis.label}>
            {axis.hint && <title>{axis.hint}</title>}
            <text
              x={x.toFixed(1)}
              y={(y - 3).toFixed(1)}
              textAnchor={anchor}
              className="fill-fg-muted text-[12px]"
            >
              {axis.label}
            </text>
            <text
              x={x.toFixed(1)}
              y={(y + 12).toFixed(1)}
              textAnchor={anchor}
              className="mono text-[12px]"
            >
              <tspan className={cx("font-semibold", tone)}>{Math.round(axis.value)}</tspan>
              <tspan className="fill-fg-subtle"> / {Math.round(axis.average)}</tspan>
            </text>
          </g>
        );
      })}
    </svg>
  );
}
