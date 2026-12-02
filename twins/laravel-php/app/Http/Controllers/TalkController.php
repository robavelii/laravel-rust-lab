<?php

namespace App\Http\Controllers;

use App\Models\Conference;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Validation\Rule;

class TalkController
{
    /**
     * Submit a talk (as a draft) while the conference's call for papers is open.
     */
    public function store(Request $request, string $slug): JsonResponse
    {
        $conference = Conference::query()->where('slug', $slug)->first() ?? abort(response()->json(['message' => 'Not Found'], 404));

        if (! $conference->isCfpOpen()) {
            abort(response()->json(['message' => 'The call for papers is closed.'], 403));
        }

        $input = $request->validate([
            'title' => ['required', 'string', 'max:255'],
            'summary' => ['required', 'string', 'max:5000'],
            'level' => ['required', Rule::in(['beginner', 'intermediate', 'advanced'])],
            'format' => ['required', Rule::in(['talk', 'workshop', 'lightning'])],
            'tags' => ['sometimes', 'array', 'max:5'],
            'tags.*' => ['required', 'string', 'max:30', 'distinct'],
        ]);

        $talk = $conference->talks()->create([
            'speaker_id' => $request->user()->id,
            'title' => $input['title'],
            'summary' => $input['summary'],
            'level' => $input['level'],
            'format' => $input['format'],
            'status' => 'draft',
            'tags' => array_values($input['tags'] ?? []),
            'submitted_at' => null,
            'decided_at' => null,
        ]);

        return response()->json($talk, 201);
    }
}
