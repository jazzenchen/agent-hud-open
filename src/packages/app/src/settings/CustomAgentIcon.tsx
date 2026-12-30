const SAFE_ICON_DATA_URL = /^data:image\/(?:png|webp);base64,[A-Za-z0-9+/=]+$/i;

export function AgentIcon({
  name,
  icon,
}: {
  name: string;
  icon?: string | null;
}) {
  if (icon && SAFE_ICON_DATA_URL.test(icon)) {
    return (
      <img
        src={icon}
        alt=""
        style={{
          width: 20,
          height: 20,
          borderRadius: 5,
          objectFit: "cover",
          display: "block",
        }}
      />
    );
  }
  const initial = Array.from(name.trim())[0]?.toUpperCase() ?? "A";
  return (
    <span
      aria-hidden="true"
      style={{
        display: "inline-flex",
        alignItems: "center",
        justifyContent: "center",
        width: 20,
        height: 20,
        borderRadius: 5,
        fontSize: 11,
        fontWeight: 600,
        background: "var(--muted)",
        color: "var(--foreground)",
      }}
    >
      {initial}
    </span>
  );
}
