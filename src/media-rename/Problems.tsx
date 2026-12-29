import type { Problem } from "./api";

export default function Problems({
  title,
  problems,
}: {
  title: string;
  problems: Problem[];
}) {
  if (problems.length === 0) return null;
  return (
    <section className="problems">
      <h2 className="label">{title}</h2>
      <ul>
        {problems.map(({ name, reason }) => (
          <li key={name}>
            <span className="old-name">{name}</span>
            <span className="error">{reason}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}
