import { Monitor, Terminal } from "lucide-react";

/** One solid mark, legible at the size of a notch wing. */
export function FlightDevice({
  source,
  size,
  light = false,
}: {
  source: string;
  size: number;
  light?: boolean;
}) {
  const ink = light ? "#18191c" : "#f8f9fc";
  const style = { display: "block" };
  if (source === "device:windows") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        style={style}
        fill={light ? "#0078d4" : "#45b6ff"}
      >
        <path d="M3 3h8.25v8.25H3zm9.75 0H21v8.25h-8.25zM3 12.75h8.25V21H3zm9.75 0H21V21h-8.25z" />
      </svg>
    );
  }
  if (source === "device:mac" || source === "device:macos") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        style={style}
        fill={ink}
      >
        <path d="M12.15 6.1c-.2-2.52 1.96-4.95 4.47-5.1.14 2.46-1.84 5.07-4.47 5.1ZM19.94 8.3c-3.34 2.06-3.21 6.58.72 8.3-.73 2.13-2.74 5.83-4.86 5.83-1.3 0-2.12-.82-3.78-.82-1.67 0-2.58.85-3.73.85-2.22 0-5.51-5.47-5.51-9.87 0-3.8 2.29-6.14 5.3-6.14 1.52 0 2.9.96 3.88.96.92 0 2.56-1.05 4.19-1.05 1.66 0 2.94.7 3.79 1.94Z" />
      </svg>
    );
  }
  const Icon = source === "device:linux" ? Terminal : Monitor;
  return <Icon size={size} style={style} color={ink} />;
}
