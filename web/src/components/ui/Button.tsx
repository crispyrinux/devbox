import type { ButtonHTMLAttributes } from "react";

export type ButtonVariant = "primary" | "secondary" | "danger" | "ghost";
export type ButtonSize = "md" | "sm";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
}

export function Button({
  variant = "secondary",
  size = "md",
  className = "",
  type = "button",
  style,
  ...rest
}: ButtonProps) {
  const variantClass =
    variant === "primary"
      ? "wb-btn-primary"
      : variant === "danger"
        ? "wb-btn-danger"
        : variant === "ghost"
          ? "inline-flex min-h-[44px] items-center justify-center gap-2 border border-transparent px-3 py-2 font-mono text-xs font-semibold tracking-[0.05em] uppercase cursor-pointer transition-colors disabled:opacity-55 disabled:cursor-not-allowed"
          : "wb-btn-secondary";

  const sizeClass =
    size === "sm" && variant !== "ghost" ? "px-3 py-1.5 text-xs font-mono" : "";

  const ghostStyle =
    variant === "ghost"
      ? {
          color: "var(--accent-primary)",
          borderRadius: "var(--radius-control)",
          ...style,
        }
      : style;

  return (
    <button
      type={type}
      className={`${variantClass} ${sizeClass} ${className}`.trim()}
      style={ghostStyle}
      {...rest}
    />
  );
}
