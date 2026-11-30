// The page sends input lines to the simulator and shows its frames and outputs.
const SIDE = 466;
const SHOWN_LINES = 300;
const POLL_MS = 50;
const MOVE_MS = 30;

const panel = document.getElementById("panel");
const frame = document.getElementById("frame");
const log = document.getElementById("log");
const statusLine = document.getElementById("status");
const linkButton = document.getElementById("link");

let nextLine = 0;
let shownFrame = 0;
let linked = true;
let touching = false;
let heldMove = null;
let moveTimer = null;

async function send(lines) {
	try {
		const response = await fetch("/input", {
			method: "POST",
			headers: { "X-Knob-Input": "1", "Content-Type": "text/plain" },
			body: lines.join("\n"),
		});
		if (!response.ok) {
			statusLine.textContent = `The simulator refused an input: ${await response.text()}`;
		}
	} catch {
		statusLine.textContent =
			"The simulator stopped, so the page can't send inputs.";
	}
}

// The panel point under the pointer, or null outside the panel.
function point(event) {
	const box = frame.getBoundingClientRect();
	const x = Math.floor(((event.clientX - box.left) * SIDE) / box.width);
	const y = Math.floor(((event.clientY - box.top) * SIDE) / box.height);
	return x >= 0 && y >= 0 && x < SIDE && y < SIDE ? `${x} ${y}` : null;
}

function sendHeldMove() {
	moveTimer = null;
	if (heldMove !== null && touching) {
		send([`touch ${heldMove}`]);
		heldMove = null;
	}
}

panel.addEventListener(
	"wheel",
	(event) => {
		event.preventDefault();
		// A line or a page of a wheel stands for three detents, and a pixel delta of 100 for one.
		const unit = event.deltaMode === 0 ? 100 : 1 / 3;
		send([`wheel ${(-event.deltaY / unit).toFixed(3)}`]);
	},
	{ passive: false },
);

panel.addEventListener("pointerdown", (event) => {
	const where = point(event);
	if (where === null) {
		return;
	}
	event.preventDefault();
	panel.focus();
	panel.setPointerCapture(event.pointerId);
	touching = true;
	send([`touch ${where}`]);
});

panel.addEventListener("pointermove", (event) => {
	const where = touching ? point(event) : null;
	if (where === null) {
		return;
	}
	heldMove = where;
	if (moveTimer === null) {
		moveTimer = setTimeout(sendHeldMove, MOVE_MS);
	}
});

function lift() {
	if (!touching) {
		return;
	}
	touching = false;
	heldMove = null;
	send(["lift"]);
}

panel.addEventListener("pointerup", lift);
panel.addEventListener("pointercancel", lift);

function toggleLink() {
	linked = !linked;
	linkButton.setAttribute("aria-pressed", String(linked));
	send([linked ? "link up" : "link down"]);
}

// The character keys act only while the panel has focus.
panel.addEventListener("keydown", (event) => {
	const lines = {
		ArrowRight: "turn cw",
		ArrowUp: "turn cw",
		ArrowLeft: "turn ccw",
		ArrowDown: "turn ccw",
		b: "press boot",
		p: "press power",
		t: "tilt",
	};
	if (event.altKey || event.ctrlKey || event.metaKey) {
		return;
	}
	if (event.key === "l") {
		event.preventDefault();
		toggleLink();
	} else if (event.key in lines) {
		event.preventDefault();
		send([lines[event.key]]);
	}
});

for (const button of document.querySelectorAll("button[data-input]")) {
	button.addEventListener("click", () => send([button.dataset.input]));
}
linkButton.addEventListener("click", toggleLink);

async function poll() {
	try {
		const response = await fetch(`/state?from=${nextLine}`);
		const state = await response.json();
		for (const line of state.lines) {
			const item = document.createElement("li");
			item.textContent = line;
			log.append(item);
		}
		while (log.childElementCount > SHOWN_LINES) {
			log.firstElementChild.remove();
		}
		if (state.lines.length > 0) {
			log.scrollTop = log.scrollHeight;
		}
		nextLine = state.next;
		if (state.frame !== shownFrame) {
			shownFrame = state.frame;
			frame.src = `/frame.png?frame=${shownFrame}`;
		}
		statusLine.textContent = "Connected to the simulator.";
	} catch {
		statusLine.textContent =
			"The simulator stopped, so the page shows its last state.";
	}
	setTimeout(poll, POLL_MS);
}

poll();
