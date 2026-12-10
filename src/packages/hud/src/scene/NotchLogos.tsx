import { BotMark } from "../BotMark";
import { botState } from "../bots/bot-state";
import type { HUDRect } from "../geometry";
import type { HUDConfig, HUDVendor } from "../model";
import { notchLogoPlaces, notchLogoWings } from "../notch-logos";

/** A notch's logos with its "Show logos" switch on: the first half on the
 * camera's left, the rest on its right, in the room the notch grew for them
 * (`widenNotch`), in the notch's own frame (left at -8, as the silhouette). */
export function NotchLogos({
  config,
  vendors,
  strip,
  reduceMotion,
}: {
  config: HUDConfig;
  vendors: HUDVendor[];
  strip: HUDRect;
  reduceMotion: boolean;
}) {
  const wings = notchLogoWings(config, vendors.length, strip.height);
  if (!wings) return null;
  const places = notchLogoPlaces(wings, strip.width);
  return (
    <>
      {vendors.map((vendor, index) => (
        <div
          key={vendor.key}
          aria-hidden="true"
          style={{
            position: "absolute",
            left: 8 + places[index],
            top: (strip.height - wings.logo) / 2,
            width: wings.logo,
            height: wings.logo,
            pointerEvents: "none",
            transition: reduceMotion ? undefined : "left 240ms ease",
          }}
        >
          <BotMark
            source={vendor.name}
            size={wings.logo}
            enabled={config.botLogos}
            state={botState({
              look:
                vendor.waiting > 0
                  ? "permission"
                  : vendor.working > 0
                    ? "plain"
                    : "idle",
            })}
          />
        </div>
      ))}
    </>
  );
}
