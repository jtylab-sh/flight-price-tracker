import { Component, type ReactNode } from "react";
import { logger } from "../../lib/logger";

interface Props {
  /** What it holds, for the log. */
  what: "section" | "calendar";
  fallback: ReactNode;
  children: ReactNode;
}

/**
 * Keeps a failure of one part of a page, such as its code not downloading,
 * to that part: the rest, and what was typed, stay.
 */
export class Boundary extends Component<Props, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override componentDidCatch(error: Error) {
    logger.error(`${this.props.what} failed`, { error });
  }

  override render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}
