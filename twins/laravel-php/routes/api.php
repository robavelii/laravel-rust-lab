<?php

use App\Http\Controllers\MeController;
use App\Http\Controllers\PingController;
use App\Http\Controllers\ProgramController;
use App\Http\Controllers\TalkController;
use Illuminate\Support\Facades\Route;

// The bench endpoints of Podium (app/src/routes/api.rs), with the same paths and JSON shapes.
Route::get('/ping', PingController::class);

Route::prefix('v1')->group(function () {
    Route::get('/conferences/{slug}/program', ProgramController::class);

    Route::middleware('auth:api')->group(function () {
        Route::get('/me', MeController::class);
        Route::post('/conferences/{slug}/talks', [TalkController::class, 'store']);
    });
});
