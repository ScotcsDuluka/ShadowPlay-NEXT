'use strict';
const misc = require('./misc');
const buildShareServer = require('./share-server');

module.exports = function buildHandlers() {
    return Object.assign({}, misc, {ShareServer: buildShareServer()});
};
