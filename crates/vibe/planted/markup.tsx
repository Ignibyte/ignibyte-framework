import dayjs from 'dayjs';

const at = dayjs();

export default function Planted() {
    return (
        <div>
            <h1>Planted</h1>
            <nav>
                <a href="/">Home</a>
            </nav>
            <h1>Another title</h1>
            <img src="/logo.png" alt="The logo" />
            <button>
                <svg viewBox="0 0 8 8" />
            </button>
            <p>
                Two
                <br />
                lines, {at}
            </p>
            <a href="https://example.com">Out</a>
            <a>Nowhere</a>
            <div className="h-2 w-full bg-blue-500"></div>
            <input placeholder="No label" />
            <ul>
                <p>No item</p>
            </ul>
            <details>More</details>
            <Missing />
        </div>
    );
}
