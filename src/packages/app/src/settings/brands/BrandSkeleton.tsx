/* What the agents' list and an agent's page look like while their data is
 * read: the shapes of the rows and cards that come, so the page does not
 * stand blank and nothing jumps when they arrive. */
import "./skeleton.css";

/** A bar of the given width standing in for a line of text. */
function Bar({
  width,
  height = 10,
}: {
  width: number | string;
  height?: number;
}) {
  return <span className="brand-skel" style={{ width, height }} />;
}

const NAMES = [96, 72, 84, 64, 108, 76];

/** The list's rows: dot, logo, name, and something at the row's end. */
export function SkeletonRows({ count = 5 }: { count?: number }) {
  return (
    <div className="settings-card brand-rows" aria-hidden>
      {NAMES.slice(0, count).map((width, index) => (
        <div key={index} className="brand-row is-skeleton">
          <span className="brand-row-open">
            <span className="brand-dot" />
            <span className="brand-skel is-logo" />
            <Bar width={width} />
          </span>
          <Bar width={index % 2 ? 34 : 58} />
        </div>
      ))}
    </div>
  );
}

/** An agent's page: its name, the capability card, and two cards below. */
export function SkeletonPage() {
  return (
    <div className="brand-page" aria-hidden>
      <header className="brand-page-header">
        <span className="brand-skel is-logo is-large" />
        <Bar width={120} height={16} />
      </header>
      <div className="settings-card brand-skel-card">
        {[
          [56, 220, 140],
          [48, 180],
          [56, 160, 120],
        ].map((line, index) => (
          <div key={index} className="brand-skel-line">
            {line.map((width, at) => (
              <Bar key={at} width={width} height={at ? 18 : 10} />
            ))}
          </div>
        ))}
      </div>
      {[2, 3].map((rows, index) => (
        <div key={index} className="brand-skel-section">
          <Bar width={90} height={12} />
          <div className="settings-card brand-skel-card">
            {Array.from({ length: rows }, (_, at) => (
              <div key={at} className="brand-skel-line is-row">
                <Bar width={at % 2 ? 140 : 190} />
                <Bar width={64} height={22} />
              </div>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}
