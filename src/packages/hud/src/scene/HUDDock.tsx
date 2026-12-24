import type { ComponentProps } from "react";
import { DockEnds } from "../ends/DockEnds";
import { HUDGroundProvider } from "../ground";
import { HUDMarkStrip } from "./HUDMarkStrip";
import { RestingStrip } from "./RestingStrip";

/** The HUD at rest, on the dock's own ground: the strip that takes the
 * pointer for the marks, the marks in it, and the dock's ends beside them.
 * The marks stand on the open panel's ground instead once it is round them. */
export function HUDDock({
  ground,
  id,
  config,
  edge,
  strip,
  frame,
  grab,
  metrics,
  vendors,
  cardVisible,
  light,
  marginStyle,
  draggable,
  dragVisual,
  dragging,
  considerDrag,
  suppressDragClick,
  nativePointer,
  followMark,
  entered,
  domExited,
  openAtTop,
  vendorUnderPointer,
  hovered,
  pointerInside,
  open,
  detached,
  sender,
  focusedVendor,
  botDirections,
  dockMemory,
  reduceMotion,
  setHovered,
  forceOpen,
  pin,
  rest,
  scene,
  ends,
  geometry,
  counts,
  fade,
  clip,
  showing,
  collapsed,
}: Omit<ComponentProps<typeof RestingStrip>, "children"> &
  Omit<ComponentProps<typeof HUDMarkStrip>, "enclosed"> &
  Omit<ComponentProps<typeof DockEnds>, "light"> & {
    ground: { solidTransparency: number };
    /** The open panel stands apart from the dock, which keeps its own ground. */
    detached: boolean;
  }) {
  return (
    <HUDGroundProvider look={ground}>
      <RestingStrip
        strip={strip}
        grab={grab}
        draggable={draggable}
        dragVisual={dragVisual}
        considerDrag={considerDrag}
        suppressDragClick={suppressDragClick}
        nativePointer={nativePointer}
        followMark={followMark}
        entered={entered}
        domExited={domExited}
        openAtTop={openAtTop}
        vendorUnderPointer={vendorUnderPointer}
        hovered={hovered}
        pin={pin}
        rest={rest}
      >
        <HUDMarkStrip
          id={id}
          config={config}
          edge={edge}
          strip={strip}
          metrics={metrics}
          vendors={vendors}
          cardVisible={cardVisible}
          light={light}
          marginStyle={marginStyle}
          dragVisual={dragVisual}
          hovered={hovered}
          pointerInside={pointerInside}
          open={open}
          enclosed={open && !detached}
          sender={sender}
          focusedVendor={focusedVendor}
          botDirections={botDirections}
          dockMemory={dockMemory}
          nativePointer={nativePointer}
          reduceMotion={reduceMotion}
          setHovered={setHovered}
          forceOpen={forceOpen}
          pin={pin}
          rest={rest}
        />
      </RestingStrip>
      <DockEnds
        ends={ends}
        geometry={geometry}
        counts={counts}
        fade={fade}
        clip={clip}
        config={config}
        edge={edge}
        strip={strip}
        frame={frame}
        cardVisible={cardVisible}
        showing={showing}
        dragging={dragging}
        light={light.dock}
        reduceMotion={reduceMotion}
        nativePointer={nativePointer}
        scene={scene}
        collapsed={collapsed}
        pointerInside={pointerInside}
        entered={entered}
        domExited={domExited}
        forceOpen={forceOpen}
      />
    </HUDGroundProvider>
  );
}
