import type { ButtonHTMLAttributes, ReactNode } from "react";

/** Compact physical-style icon control (modal close, copy, etc.). */
export function IconButton({
  label,
  children,
  className,
  ...rest
}: {
  label: string;
  children: ReactNode;
} & Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children" | "aria-label">) {
  return (
    <button
      {...rest}
      aria-label={label}
      className={["btn-physical icon-btn", className].filter(Boolean).join(" ")}
      title={label}
      type={rest.type ?? "button"}
    >
      {children}
    </button>
  );
}

export function CloseIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 16 16">
      <path d="m4 4 8 8m0-8-8 8" />
    </svg>
  );
}

export function CopyIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 16 16">
      <rect x="5.5" y="5.5" width="7" height="8" rx="0.5" />
      <path d="M3.5 10.5V3.5h7" />
    </svg>
  );
}
