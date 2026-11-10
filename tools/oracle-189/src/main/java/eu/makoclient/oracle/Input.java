package eu.makoclient.oracle;

final class Input {
	final boolean forward;
	final boolean back;
	final boolean left;
	final boolean right;
	final boolean jump;
	final boolean sneak;
	final boolean sprint;
	final boolean attackHeld;
	final boolean click;
	final Float yaw;
	final Float pitch;
	final double[] velocity;
	final Integer slot;

	Input(Scenario.Step step, boolean first) {
		String keys = step.keys;
		forward = keys.indexOf('W') >= 0;
		back = keys.indexOf('S') >= 0;
		left = keys.indexOf('A') >= 0;
		right = keys.indexOf('D') >= 0;
		jump = keys.indexOf('J') >= 0;
		sneak = keys.indexOf('N') >= 0;
		sprint = keys.indexOf('R') >= 0;
		attackHeld = keys.indexOf('L') >= 0;
		click = keys.indexOf('C') >= 0 || attackHeld && first;
		yaw = step.yaw;
		pitch = step.pitch;
		velocity = first ? step.velocity : null;
		slot = first ? step.slot : null;
	}
}
