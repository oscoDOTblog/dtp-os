import { count } from "./format";

const cityOf = (timeZone: string) =>
  timeZone.slice(timeZone.indexOf("/") + 1).replaceAll("_", " ");

const HERE = cityOf(Intl.DateTimeFormat().resolvedOptions().timeZone);

const REGIONS = new Map<string, string[]>();
for (const timeZone of Intl.supportedValuesOf("timeZone")) {
  if (!timeZone.includes("/") || timeZone.startsWith("Etc/")) continue;
  const region = timeZone.slice(0, timeZone.indexOf("/"));
  REGIONS.set(region, [...(REGIONS.get(region) ?? []), timeZone]);
}

export default function TimeZonePicker({
  videos,
  value,
  disabled,
  onChange,
}: {
  videos: number;
  value: string | null;
  disabled: boolean;
  onChange: (timeZone: string | null) => void;
}) {
  return (
    <div className="time-zone">
      <label htmlFor="time-zone">
        <strong>
          Where {videos === 1 ? "was the video" : "were the videos"} taken?
        </strong>{" "}
        {count(videos, "video")} saved the time in UTC, so the new name depends
        on the place.
      </label>
      <select
        id="time-zone"
        value={value ?? ""}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value || null)}
      >
        <option value="">Same as here ({HERE})</option>
        {/* Some cameras write local time where UTC belongs. */}
        <option value="UTC">Don't convert the time</option>
        {[...REGIONS].map(([region, timeZones]) => (
          <optgroup key={region} label={region}>
            {timeZones.map((timeZone) => (
              <option key={timeZone} value={timeZone}>
                {cityOf(timeZone)}
              </option>
            ))}
          </optgroup>
        ))}
      </select>
    </div>
  );
}
