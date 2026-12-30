// Collects findings on the video's absolute frame axis and prints them in
// playing order.

interface Finding {
  frame: number;
  text: string;
}

export class Report {
  private readonly errors: Finding[] = [];
  private readonly warnings: Finding[] = [];

  constructor(private readonly fps: number) {}

  clock(frame: number): string {
    const seconds = frame / this.fps;
    const rest = (seconds % 60).toFixed(2).padStart(5, "0");
    return `${Math.floor(seconds / 60)}:${rest}`;
  }

  error(frame: number, kind: string, message: string): void {
    this.errors.push(this.finding(frame, kind, message));
  }

  warn(frame: number, kind: string, message: string): void {
    this.warnings.push(this.finding(frame, kind, message));
  }

  print(title: string): void {
    console.log(
      `${title}: ${this.errors.length} errors, ${this.warnings.length} warnings`,
    );
    for (const findings of [this.errors, this.warnings]) {
      findings.sort((a, b) => a.frame - b.frame);
      for (const text of new Set(findings.map((finding) => finding.text))) {
        console.log(`  ${text}`);
      }
    }
  }

  passed(strict: boolean): boolean {
    return this.errors.length === 0 && (!strict || this.warnings.length === 0);
  }

  private finding(frame: number, kind: string, message: string): Finding {
    return { frame, text: `${this.clock(frame)} ${kind.padEnd(8)} ${message}` };
  }
}
