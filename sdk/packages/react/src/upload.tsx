import { useState } from "react";
import { z } from "zod";

export const fileUploadSchema = z.strictObject({
  component: z.literal("FileUpload@1"),
  label: z.string().trim().min(1).max(120),
  extensions: z
    .array(z.string().regex(/^\.[a-z0-9]{1,10}$/))
    .min(1)
    .max(8),
  maxBytes: z
    .number()
    .int()
    .min(1)
    .max(16 * 1024 * 1024),
});

export function FastgenticFileUpload({
  spec,
  onSelect,
  disabled = false,
}: {
  spec: unknown;
  onSelect: (file: File | null) => void;
  disabled?: boolean;
}) {
  const [invalid, setInvalid] = useState(false);
  const parsed = fileUploadSchema.safeParse(spec);
  if (!parsed.success)
    return <p role="alert">Unsupported attachment control.</p>;
  const { label, extensions, maxBytes } = parsed.data;
  return (
    <div>
      <label>
        {label}
        <input
          type="file"
          accept={extensions.join(",")}
          disabled={disabled}
          onChange={(event) => {
            const input = event.currentTarget;
            const file = input.files?.item(0) ?? null;
            const rejected =
              !!file &&
              (file.size < 1 ||
                file.size > maxBytes ||
                !extensions.some((ext) =>
                  file.name.toLowerCase().endsWith(ext),
                ));
            if (rejected) input.value = "";
            setInvalid(rejected);
            onSelect(rejected ? null : file);
          }}
        />
      </label>
      {invalid && (
        <span role="alert">
          Choose a non-empty {extensions.join(" or ")} file of at most{" "}
          {maxBytes} bytes.
        </span>
      )}
    </div>
  );
}
