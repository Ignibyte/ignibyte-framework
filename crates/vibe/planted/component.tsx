function Filters() {
    return (
        <div>
            <input name="search" />
            <button>Search</button>
        </div>
    );
}

function Card() {
    return <div>Mine</div>;
}

export default function Planted() {
    return (
        <div>
            <h1>Planted</h1>
            <Filters />
            <Card />
        </div>
    );
}
