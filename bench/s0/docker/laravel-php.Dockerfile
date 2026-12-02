# syntax=docker/dockerfile:1.7
# Laravel's own Laravel PHP chirper app (upstream/laravel-php): PHP 8.5, Octane on
# FrankenPHP, 4 workers. Stands in for Laravel Cloud's native PHP runtime with
# "Use Octane as runtime" on. Build context: bench/s0/upstream/laravel-php.

ARG FRANKENPHP_IMAGE=dunglas/frankenphp:1.14.0-php8.5-trixie
ARG COMPOSER_IMAGE=composer:2.9.8

FROM ${COMPOSER_IMAGE} AS composer

FROM ${FRANKENPHP_IMAGE}
# pdo_mysql for the database, pcntl for Octane's signal handling, zip for Composer to
# unpack dist archives. OPcache is built into PHP 8.5. Production php.ini, as a hosted
# runtime would use.
RUN install-php-extensions pdo_mysql pcntl zip \
    && cp "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini"
COPY --from=composer /usr/bin/composer /usr/bin/composer

WORKDIR /app
COPY . .
# Their build command, minus config:cache and route:cache, which need the runtime
# environment and so run in the entrypoint instead.
RUN composer install --no-dev --prefer-dist --optimize-autoloader --no-interaction \
    && mkdir -p storage/framework/cache storage/framework/sessions storage/framework/views storage/logs bootstrap/cache

COPY --chmod=0755 --from=s0 docker/laravel-php-entrypoint.sh /usr/local/bin/s0-entrypoint
EXPOSE 8000
ENTRYPOINT ["s0-entrypoint"]
