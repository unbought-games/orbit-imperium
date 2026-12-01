import { Component, createRef, type ReactNode } from 'react'

type Props = { record: { id: string }; children: ReactNode }
type Position = { anchor: Element; top: number }

// Snapshot at commit time: the reader can move or open a control while the
// art desk's response is still in flight.
export class PrintPosition extends Component<Props> {
  private root = createRef<HTMLDivElement>()
  getSnapshotBeforeUpdate(previous: Props): Position | null {
    const root = this.root.current
    if (
      !root ||
      previous.record === this.props.record ||
      previous.record.id !== this.props.record.id
    )
      return null
    const focused = document.activeElement
    const focusBox = focused?.getBoundingClientRect()
    if (
      focused &&
      root.contains(focused) &&
      focusBox &&
      focusBox.bottom > 0 &&
      focusBox.top < window.innerHeight
    )
      return { anchor: focused, top: focusBox.top }
    if (window.scrollY === 0) return null
    const box = root.getBoundingClientRect()
    const target = document.elementFromPoint(
      box.left + box.width / 2,
      window.innerHeight / 3,
    )
    if (!target || target === root || !root.contains(target)) return null
    return { anchor: target, top: target.getBoundingClientRect().top }
  }
  componentDidUpdate(
    _previous: Props,
    _state: unknown,
    position: Position | null,
  ) {
    if (!position?.anchor.isConnected) return
    const shift = position.anchor.getBoundingClientRect().top - position.top
    if (Math.abs(shift) > 0.5)
      window.scrollBy({ top: shift, behavior: 'instant' })
  }
  render() {
    return <div ref={this.root}>{this.props.children}</div>
  }
}
