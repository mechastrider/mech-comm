import {
  useEffect,
  useRef,
  useState,
  type ReactNode,
  type SelectHTMLAttributes,
} from "react";

type Props = Omit<SelectHTMLAttributes<HTMLSelectElement>, "value" | "onChange"> & {
  value: string;
  onValueChange: (value: string) => void;
  children: ReactNode;
};

/// WebView2 closes native <select> menus when React re-renders the element
/// during snapshot polling. While the user is interacting, freeze option children
/// and drive `value` locally; the rest of the UI can keep polling normally.
export function WebViewSafeSelect({
  value: remoteValue,
  onValueChange,
  children,
  onPointerDown,
  onFocus,
  onBlur,
  ...rest
}: Props) {
  const [interacting, setInteracting] = useState(false);
  const [localValue, setLocalValue] = useState(remoteValue);
  const frozenChildren = useRef(children);
  const interactingRef = useRef(false);

  useEffect(() => {
    if (!interactingRef.current) {
      setLocalValue(remoteValue);
    }
  }, [remoteValue]);

  const beginInteracting = () => {
    if (!interactingRef.current) {
      frozenChildren.current = children;
      setLocalValue(remoteValue);
    }
    interactingRef.current = true;
    setInteracting(true);
  };

  const endInteracting = () => {
    interactingRef.current = false;
    setInteracting(false);
    setLocalValue(remoteValue);
  };

  if (!interacting) {
    frozenChildren.current = children;
  }

  const displayed = interacting ? localValue : remoteValue;

  return (
    <select
      {...rest}
      value={displayed}
      onPointerDown={(event) => {
        beginInteracting();
        onPointerDown?.(event);
      }}
      onFocus={(event) => {
        beginInteracting();
        onFocus?.(event);
      }}
      onBlur={(event) => {
        endInteracting();
        onBlur?.(event);
      }}
      onChange={(event) => {
        const next = event.target.value;
        setLocalValue(next);
        onValueChange(next);
      }}
    >
      {interacting ? frozenChildren.current : children}
    </select>
  );
}
