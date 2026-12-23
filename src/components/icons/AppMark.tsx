/**
 * The app icon: a recording light, and the lines it leaves behind. The same
 * drawing makes the files in src-tauri/icons (scripts/make-icons.py).
 */
const AppMark = ({
  width,
  height,
  className,
}: {
  width?: number | string;
  height?: number | string;
  className?: string;
}) => (
  <svg
    width={width ?? 64}
    height={height ?? width ?? 64}
    viewBox="0 0 64 64"
    className={className}
    xmlns="http://www.w3.org/2000/svg"
  >
    <rect x={3} y={3} width={58} height={58} rx={11} fill="#14615c" />
    <circle cx={20} cy={23} r={8.5} fill="#f2b53c" />
    <path
      d="M36 23 H50 M14 38 H50 M14 49 H37"
      stroke="#eaf3f0"
      strokeWidth={5}
      strokeLinecap="round"
    />
  </svg>
);

export default AppMark;
