/* What Agent HUD has in one agent, on its page under Agents: where
 * something it added is missing or out of date, the components card with
 * its fix buttons at the page's top; otherwise one line at the page's foot,
 * what works, that opens to the components and what the agent can do. */
import { useState, type ComponentProps } from "react";
import type { BrandRow, LaunchCheck } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { useFormat } from "@agent-hud/ui/format-context";
import { LinkButton } from "../SettingsControls";
import { Section } from "../SettingsPrimitives";
import { abilityStates, BrandAbilities, canName } from "./BrandAbilities";
import { BrandFittings } from "./BrandFittings";
import { brandProblem } from "./agent-items";

type Props = {
  t: Translate;
  row: BrandRow;
  check: LaunchCheck | null;
  fix: ComponentProps<typeof BrandFittings>["fix"];
};

/** The components card at the page's top, only while something is wrong. */
export function BrandTrouble({ t, row, check, fix }: Props) {
  if (!row.here || brandProblem(check, row.id) === null) return null;
  return <BrandFittings t={t} row={row} check={check} fix={fix} />;
}

/** The line at the page's foot: what works, opening to the whole of it. */
export function BrandStatus({ t, row, check, fix }: Props) {
  const { language } = useFormat();
  const [open, setOpen] = useState(false);
  if (!row.here || row.engines.length === 0) return null;
  const trouble = brandProblem(check, row.id) !== null;
  const works = abilityStates(row)
    .filter((one) => one.state === "go")
    .map((one) => canName(t, one.can));
  // In the interface language's own way of listing, where it has one.
  const listed = (() => {
    try {
      return new Intl.ListFormat(language, { type: "conjunction" }).format(
        works,
      );
    } catch {
      return works.join(", ");
    }
  })();
  return (
    <Section
      title={t("Status")}
      action={
        <LinkButton onClick={() => setOpen((value) => !value)}>
          {open ? t("Hide details") : t("Details")}
        </LinkButton>
      }
    >
      <div className="brand-check brand-status" role="status">
        <span className={`brand-dot is-${trouble ? "orange" : "green"}`} />
        <span>
          {!check
            ? t("Checking…")
            : trouble
              ? t(
                  "Something Agent HUD adds is missing. See the top of this page.",
                )
              : works.length
                ? t("Connected. Works here: {{what}}.", { what: listed })
                : t("Connected.")}
        </span>
      </div>
      {open && (
        <>
          <BrandAbilities t={t} row={row} />
          {!trouble && (
            <BrandFittings t={t} row={row} check={check} fix={fix} />
          )}
        </>
      )}
    </Section>
  );
}
