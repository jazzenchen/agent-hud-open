/* The controls that sit at a Settings row's right: switches, segments, menus,
 * sliders and buttons, and the disabled state that says why. */
import {
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import { Button } from "@agent-hud/ui/components/button";
import { Slider } from "@agent-hud/ui/components/slider";
import { Switch } from "@agent-hud/ui/components/switch";
import { Tabs, TabsList, TabsTrigger } from "@agent-hud/ui/components/tabs";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@agent-hud/ui/components/select";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@agent-hud/ui/components/tooltip";
import { Row } from "./SettingsPrimitives";

const nativeUnavailable =
  "This native integration is not available in this version.";

/** A disabled control with the reason on hover. */
export function Unavailable({
  children,
  reason = nativeUnavailable,
}: {
  children: ReactNode;
  reason?: string;
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span tabIndex={0} style={{ display: "inline-flex" }}>
          {children}
        </span>
      </TooltipTrigger>
      <TooltipContent style={{ maxWidth: 280 }}>{reason}</TooltipContent>
    </Tooltip>
  );
}

export function ToggleRow({
  title,
  subtitle,
  checked,
  change,
  disabled,
  tag,
  icon,
  reason,
  below,
  anchor,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  checked: boolean;
  change?: (value: boolean) => void;
  disabled?: boolean;
  tag?: ReactNode;
  icon?: ReactNode;
  reason?: string;
  below?: ReactNode;
  /** What the guide calls this row (`data-guide`). */
  anchor?: string;
}) {
  const control = (
    <Switch
      aria-label={typeof title === "string" ? title : undefined}
      checked={checked}
      onCheckedChange={change}
      disabled={disabled}
    />
  );
  return (
    <Row
      title={title}
      subtitle={subtitle}
      tag={tag}
      icon={icon}
      below={below}
      anchor={anchor}
    >
      {disabled && reason ? (
        <Unavailable reason={reason}>{control}</Unavailable>
      ) : (
        control
      )}
    </Row>
  );
}

export function Segments({
  activationMode,
  label,
  value,
  options,
  change,
  disabled = false,
}: {
  label: string;
  value: string;
  options: [string, string][];
  activationMode?: "manual" | "automatic";
  change: (value: string) => void;
  disabled?: boolean;
}) {
  return (
    <Tabs
      activationMode={activationMode}
      value={value}
      onValueChange={change}
      className="settings-segments"
    >
      <TabsList aria-label={label}>
        {options.map(([key, name]) => (
          <TabsTrigger key={key} value={key} disabled={disabled}>
            {name}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

export function Menu({
  label,
  value,
  options,
  change,
  disabled = false,
  reason,
  width = 140,
  placeholder,
}: {
  label: string;
  value: string;
  options: [string, ReactNode][];
  change?: (value: string) => void;
  disabled?: boolean;
  reason?: string;
  width?: number | "auto";
  placeholder?: string;
}) {
  // Rendering the Radix root realigns the list with its selected row. Keep
  // the open menu stable across snapshots, but send edits to the latest handler.
  const [frozen, setFrozen] = useState<typeof options | null>(null);
  const shown = frozen ?? options;
  const handler = useRef(change);
  useLayoutEffect(() => {
    handler.current = change;
  }, [change]);
  const control = useMemo(
    () => (
      <Select
        value={value}
        onValueChange={(next) => handler.current?.(next)}
        disabled={disabled}
        onOpenChange={(open) => setFrozen(open ? shown : null)}
      >
        <SelectTrigger
          aria-label={label}
          className="settings-select"
          size="sm"
          style={{ width }}
        >
          <SelectValue placeholder={placeholder} />
        </SelectTrigger>
        {/* Radix keeps the rest of Settings inert until the exit animation
            ends. WebKit can leave that invisible menu mounted indefinitely. */}
        <SelectContent className="data-[state=closed]:animate-none!">
          {shown.map(([key, name]) => (
            <SelectItem key={key} value={key} className="settings-select-item">
              {name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    ),
    [shown, value, disabled, label, width, placeholder],
  );
  return disabled && reason ? (
    <Unavailable reason={reason}>{control}</Unavailable>
  ) : (
    control
  );
}

/** A slider row: name, track, value. */
export function Slide({
  title,
  value,
  min,
  max,
  step,
  change,
  commit,
  format,
  disabled = false,
}: {
  title: string;
  value: number;
  min: number;
  max: number;
  step: number;
  change: (value: number) => void;
  /** The drag has ended, at `value`. A slider whose every step costs more
   * than showing it (saving a large setting, say) shows each step through
   * `change` and saves through this, once. */
  commit?: (value: number) => void;
  format: (value: number) => string;
  disabled?: boolean;
}) {
  return (
    <div className="settings-row settings-slider-row">
      <div className="settings-row-main">
        <label className="settings-slider-label">{title}</label>
        <Slider
          aria-label={title}
          min={min}
          max={max}
          step={step}
          value={[value]}
          disabled={disabled}
          onValueChange={(values) => change(values[0])}
          onValueCommit={(values) => commit?.(values[0])}
          className="settings-slider"
        />
        <output className="settings-slider-value">{format(value)}</output>
      </div>
    </div>
  );
}

export function SmallButton({
  children,
  onClick,
  disabled = false,
  variant = "outline",
}: {
  children: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  variant?: "outline" | "default" | "destructive";
}) {
  return (
    <Button
      variant={variant}
      size="sm"
      disabled={disabled}
      onClick={onClick}
      className="settings-button"
    >
      {children}
    </Button>
  );
}

/** A text-only action, for "Change key", "Copy" and the like. */
export function LinkButton({
  children,
  onClick,
  href,
  disabled = false,
  tone = "accent",
}: {
  children: ReactNode;
  onClick?: () => void;
  href?: string;
  disabled?: boolean;
  tone?: "accent" | "destructive";
}) {
  const className = `settings-link${tone === "destructive" ? " is-destructive" : ""}`;
  return href ? (
    <a className={className} href={href} target="_blank" rel="noreferrer">
      {children}
    </a>
  ) : (
    <button
      type="button"
      className={className}
      onClick={onClick}
      disabled={disabled}
    >
      {children}
    </button>
  );
}

/** The arrow at a row's end that opens the row's own page. */
export function OpenButton({
  label,
  onClick,
}: {
  label: string;
  onClick: () => void;
}) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="settings-open"
    >
      <ChevronRight size={14} />
    </Button>
  );
}

/** The arrow at a row's end that opens what the row holds under itself. */
export function ExpandButton({
  label,
  open,
  onClick,
}: {
  label: string;
  open: boolean;
  onClick: () => void;
}) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={label}
      aria-expanded={open}
      title={label}
      onClick={onClick}
      className={`settings-open settings-expand${open ? " is-open" : ""}`}
    >
      <ChevronDown size={14} />
    </Button>
  );
}
