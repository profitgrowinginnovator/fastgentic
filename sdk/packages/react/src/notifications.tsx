import { z } from "zod";
const label = z.string().trim().min(1).max(120);
export const notificationListSchema = z.strictObject({
  component: z.literal("NotificationList@1"),
  title: label,
  empty: label,
});
const itemsSchema = z
  .array(
    z.strictObject({
      sequence: z.number().int().min(1).max(Number.MAX_SAFE_INTEGER),
      text: z.string().trim().min(1).max(512),
    }),
  )
  .max(32)
  .refine((items) =>
    items.every((item, i) => i === 0 || item.sequence > items[i - 1]!.sequence),
  );
export function FastgenticNotificationList({
  spec,
  items,
}: {
  spec: unknown;
  items: unknown;
}) {
  const view = notificationListSchema.safeParse(spec),
    data = itemsSchema.safeParse(items);
  if (!view.success || !data.success)
    return <p role="alert">Invalid notification list.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      {data.data.length ? (
        <ol>
          {data.data.map((n) => (
            <li key={n.sequence}>{n.text}</li>
          ))}
        </ol>
      ) : (
        <p>{view.data.empty}</p>
      )}
    </section>
  );
}
