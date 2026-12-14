// GitHub's mark (Octicons' `mark-github`, MIT), drawn whole in the current colour, as GitHub's logo
// guidelines allow for a link to a project on GitHub: never reshaped, recoloured only as one
// colour, never as winer's own mark. Lucide has no brand icons.
import type { SVGProps } from "react";

export function GitHubMark({
  size = 16,
  ...rest
}: { size?: number } & Omit<SVGProps<SVGSVGElement>, "width" | "height" | "viewBox">) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden
      focusable="false"
      {...rest}
    >
      <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" />
    </svg>
  );
}

/** The mark on an `inset` tile: 32px in the Star invitation's toast, 52px in its dialog. */
export function GitHubTile({ size }: { size: 32 | 52 }) {
  return (
    <span
      aria-hidden
      className={
        size === 52
          ? "grid size-13 shrink-0 place-items-center rounded-10 bg-inset text-fg hairline"
          : "grid size-8 shrink-0 place-items-center rounded-6 bg-inset text-fg hairline"
      }
    >
      <GitHubMark size={size === 52 ? 28 : 18} />
    </span>
  );
}
