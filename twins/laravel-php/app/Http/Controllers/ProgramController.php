<?php

namespace App\Http\Controllers;

use App\Models\Conference;
use App\Models\Talk;
use Illuminate\Http\JsonResponse;

/**
 * The public programme: accepted talks only, safe for anonymous visitors.
 */
class ProgramController
{
    public function __invoke(string $slug): JsonResponse
    {
        $conference = Conference::query()->where('slug', $slug)->first() ?? abort(response()->json(['message' => 'Not Found'], 404));

        $talks = $conference->talks()
            ->whereIn('status', ['accepted', 'confirmed'])
            ->with('speaker')
            ->orderByDesc('id')
            ->paginate(20)
            ->through(fn (Talk $talk) => [
                'id' => $talk->id,
                'title' => $talk->title,
                'summary' => $talk->summary,
                'level' => $talk->level,
                'format' => $talk->format,
                'tags' => $talk->tags,
                'speaker' => [
                    'id' => $talk->speaker->id,
                    'name' => $talk->speaker->name,
                    'bio' => $talk->speaker->bio,
                ],
            ]);

        return response()->json($talks);
    }
}
