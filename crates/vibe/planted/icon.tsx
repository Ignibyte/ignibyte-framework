import { House, Huose } from 'lucide-react';
import { Trash2 as Bin } from 'lucide-react';

export default function Planted() {
    return (
        <div>
            <h1>Planted</h1>
            <House />
            <Huose />
            <Bin />
            <button>
                <House />
            </button>
        </div>
    );
}
