import { useEffect, useId, useRef, useState } from "react";
import { LiquidMetal } from "@paper-design/shaders-react";

/** Mona Sans ExtraBold Expanded "R" with its contours merged. Decoration, not the logo. */
const LETTER =
  "M0 260H71.9V168.6H142.6Q156.5 168.6 164.4 171.7Q172.2 174.7 175.6 181.6Q178.9 188.5 178.9 199.7V233.8Q178.9 241.1 179.2 247.7Q179.4 254.2 181 260H254Q252.1 252.9 251.6 246.8Q251 240.6 251 233V188.6Q251 174.3 246.2 164.4Q241.4 154.6 232.3 148.6Q223.2 142.6 210 140.5V138.3Q231.4 132.1 244.5 115.5Q257.6 98.8 257.6 73.4Q257.6 60 254.2 48.7Q250.8 37.5 243.6 28.5Q236.5 19.6 225.5 13.1Q214.4 6.6 199.4 3.3Q184.3 0 165 0H0ZM71.9 117.3V54.1H141.3Q151.1 54.1 159.1 55.6Q167.1 57.2 172.8 60.6Q178.5 64 181.6 70Q184.7 75.9 184.7 84.4Q184.7 99.1 175.5 108.2Q166.3 117.3 141.3 117.3H71.9Z";

const LENS_BAND = 46;
/** Page pixels per map pixel. The map is decoded every frame: at 2 the page dropped to 41 fps. */
const MAP_STEP = 4;
const CHANNELS = [
  { id: "r", scale: 150, matrix: "1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0" },
  { id: "g", scale: 138, matrix: "0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 1 0" },
  { id: "b", scale: 126, matrix: "0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 1 0" },
];

interface Lens {
  width: number;
  height: number;
  map: string;
}

/** Displacement map of a rounded glass slab: flat inside, bending hardest at the rim. */
function buildLens(width: number, height: number, radius: number): Lens | null {
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(width / MAP_STEP);
  canvas.height = Math.ceil(height / MAP_STEP);
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  const image = ctx.createImageData(canvas.width, canvas.height);
  const edge = (x: number, y: number) => {
    const qx = Math.abs(x - width / 2) - width / 2 + radius;
    const qy = Math.abs(y - height / 2) - height / 2 + radius;
    return (
      Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) +
      Math.min(Math.max(qx, qy), 0) -
      radius
    );
  };
  for (let j = 0; j < canvas.height; j++) {
    for (let i = 0; i < canvas.width; i++) {
      const x = (i + 0.5) * MAP_STEP;
      const y = (j + 0.5) * MAP_STEP;
      const inside = -edge(x, y);
      let dx = 0;
      let dy = 0;
      if (inside < LENS_BAND) {
        const t = 1 - Math.max(inside, 0) / LENS_BAND;
        const bend = 1 - Math.sqrt(1 - t ** 3);
        const nx = edge(x + 1, y) - edge(x - 1, y);
        const ny = edge(x, y + 1) - edge(x, y - 1);
        const length = Math.hypot(nx, ny) || 1;
        dx = (nx / length) * bend;
        dy = (ny / length) * bend;
      }
      image.data.set(
        [128 - dx * 127, 128 - dy * 127, 128, 255],
        (j * canvas.width + i) * 4,
      );
    }
  }
  ctx.putImageData(image, 0, 0);
  return { width, height, map: canvas.toDataURL() };
}

/**
 * Home-page artwork: slow liquid, a barely visible R, and one sheet of clear
 * glass over the whole page.
 */
export function LivingEmblemBackdrop({ moving }: { moving: boolean }) {
  const id = useId().replace(/[^\w-]/g, "");
  const rootRef = useRef<HTMLDivElement>(null);
  const [lens, setLens] = useState<Lens | null>(null);

  useEffect(() => {
    let frame = 0;
    const measure = () => {
      const root = rootRef.current;
      if (!root?.offsetWidth) return;
      setLens(
        buildLens(
          root.offsetWidth,
          root.offsetHeight,
          parseFloat(getComputedStyle(root).borderTopLeftRadius) || 0,
        ),
      );
    };
    const onResize = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measure);
    };
    measure();
    window.addEventListener("resize", onResize);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", onResize);
    };
  }, []);

  return (
    <div
      ref={rootRef}
      className="v2-liquid pointer-events-none absolute inset-0 overflow-hidden select-none"
      aria-hidden="true"
      data-testid="v2-living-backdrop"
    >
      {lens && (
        <svg width="0" height="0" className="absolute">
          <filter
            id={`${id}-lens`}
            x="0"
            y="0"
            width={lens.width}
            height={lens.height}
            filterUnits="userSpaceOnUse"
            colorInterpolationFilters="sRGB"
          >
            <feImage
              href={lens.map}
              x="0"
              y="0"
              width={lens.width}
              height={lens.height}
              preserveAspectRatio="none"
              result="map"
            />
            {CHANNELS.map((c) => (
              <feDisplacementMap
                key={c.id}
                in="SourceGraphic"
                in2="map"
                scale={c.scale}
                xChannelSelector="R"
                yChannelSelector="G"
                result={`bent-${c.id}`}
              />
            ))}
            {CHANNELS.map((c) => (
              <feColorMatrix
                key={c.id}
                in={`bent-${c.id}`}
                values={c.matrix}
                result={c.id}
              />
            ))}
            <feBlend in="r" in2="g" mode="screen" result="rg" />
            <feBlend in="rg" in2="b" mode="screen" />
          </filter>
        </svg>
      )}

      <div
        className="v2-liquid-scene absolute inset-0 overflow-hidden"
        style={
          lens
            ? { filter: `url(#${id}-lens) saturate(1.35) brightness(1.08)` }
            : undefined
        }
      >
        <div className="v2-liquid-flow absolute -inset-[6%]">
          {typeof WebGL2RenderingContext !== "undefined" && (
            <LiquidMetal
              className="h-full w-full"
              fit="cover"
              scale={1}
              shape="none"
              colorBack="#00000000"
              colorTint="#ffffff"
              repetition={1.6}
              shiftRed={0}
              shiftBlue={0}
              contour={0.2}
              softness={0.9}
              distortion={0.35}
              angle={35}
              speed={moving ? 0.3 : 0}
              frame={5400}
              // Soft shapes need few pixels; this keeps weak GPUs comfortable
              minPixelRatio={1}
              maxPixelCount={400_000}
            />
          )}
        </div>
        <svg
          viewBox="-1 -1 260 262"
          className="v2-liquid-letter absolute end-[104px] top-16 h-[260px]"
        >
          <pattern
            id={`${id}-dots`}
            width="5.5"
            height="5.5"
            patternUnits="userSpaceOnUse"
          >
            <circle cx="2.75" cy="2.75" r="1.95" fill="currentColor" />
          </pattern>
          <path
            d={LETTER}
            fill={`url(#${id}-dots)`}
            stroke="currentColor"
            strokeOpacity="0.8"
          />
        </svg>
      </div>

      <div className="v2-liquid-scrim absolute -start-[14%] -top-[18%] h-[84%] w-[76%]" />
      <div className="v2-liquid-glass absolute inset-0" />
    </div>
  );
}
