/** The glass lab's sample page: a heading, cards and colours to judge the
 * glass and what reads over it. */
export function Sample({
  pageDark,
  cards,
}: {
  pageDark: boolean;
  cards: number;
}) {
  return (
    <main
      style={{
        padding: 18,
        display: "flex",
        flexDirection: "column",
        gap: 14,
        overflow: "auto",
      }}
    >
      <div style={{ fontSize: 22, fontWeight: 700 }}>
        What lies behind should show through, blurred
      </div>
      <div style={{ opacity: 0.75, maxWidth: 560 }}>
        Drag this window over a busy wallpaper or a window full of text. Sharp
        edges behind it mean no blur is drawn; a soft, frosted picture means the
        glass is there.
      </div>
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(3, 1fr)",
          gap: 12,
        }}
      >
        {["Tokens today", "Cost this week", "Sessions"].map((title, index) => (
          <div
            key={title}
            style={{
              background: `rgba(${pageDark ? "40,40,44" : "255,255,255"},${cards})`,
              borderRadius: 12,
              padding: 14,
              border: `1px solid rgba(${pageDark ? "255,255,255" : "0,0,0"},0.08)`,
            }}
          >
            <div style={{ opacity: 0.7 }}>{title}</div>
            <div style={{ fontSize: 26, fontWeight: 700, marginTop: 6 }}>
              {["1.2 M", "$14.30", "37"][index]}
            </div>
          </div>
        ))}
      </div>
      <div style={{ display: "flex", gap: 8 }}>
        {["#d97757", "#10a37f", "#4285f4", "#a855f7"].map((color) => (
          <div
            key={color}
            style={{
              width: 60,
              height: 24,
              borderRadius: 6,
              background: color,
            }}
          />
        ))}
      </div>
      <div style={{ opacity: 0.55 }}>
        Secondary text at 55% to judge legibility over the glass.
      </div>
    </main>
  );
}
