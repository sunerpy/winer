import { TIER_COLORS, type Rank } from "@winer/shared";

/** Facets are lit from the upper left. The adjacent rank label carries the actual tier and division. */
export function RankEmblem({ rank, size = 54 }: { rank: Rank; size?: number }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 120 86"
      width={size}
      height={Math.round(size * 0.72)}
      className="shrink-0"
      style={{ color: TIER_COLORS[rank.tier] }}
      fill="currentColor"
    >
      {[false, true].map((right) => (
        <g key={String(right)} transform={right ? "translate(120) scale(-1 1)" : undefined}>
          <path d="M60 12 29 6 34 20 7 14 17 46 30 54 23 51 39 70 60 82Z" />
          <path
            className="fill-black/40"
            d="M7 14 35 26 60 70 60 82 25 52 40 58 19 42 13 32 24 34Z"
          />
          <path
            className="fill-white/75"
            d="M29 6 46 17 49 24ZM7 14 35 21 41 30ZM14 32 34 36 41 47 26 42Z"
          />
          <path
            className="fill-white/40"
            d="M7 14 34 29 37 42 23 33ZM23 51 43 56 52 70 34 62ZM40 70 60 82 53 71Z"
          />
          <path d="M29 39 60 9V78L43 60Z" />
          <path className="fill-black/50" d="M29 39 60 9V15L35 38 46 54 60 73V78L43 60Z" />
          <path className="fill-white/70" d="M35 36 60 13V18L44 31ZM60 4 50 17 60 13Z" />
          <path className="fill-black/45" d="M36 32 60 15V61Z" />
          <path d="M38 33 60 21V57Z" />
          <path className="fill-white/60" d="M38 33 60 21 53 32 60 57Z" />
        </g>
      ))}
      <path className="fill-black/30" d="M60 28 66 32 60 55Z" />
      <path className="fill-white/90" d="M60 19 61 27 71 29 61 31 60 37 58 31 49 29 58 27Z" />
    </svg>
  );
}
